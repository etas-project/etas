//! Canonical SDK object storage and optional, rebuildable object-pack caches.
//! Cache bytes have no independent execution authority: every object is checked
//! against the immutable SDK manifest before the compiler links it.
use super::{LoadedStdSdk, StdBundleFile, invalid, write_file};
use crate::DriverError;
use etas_frontend::{
    ModuleId,
    library_hir::{
        LibraryHirImage,
        objects::{LibraryObjectArchive, LibraryObjectIndex, ObjectUse},
    },
};
use etas_hir::HirItemId;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{self, Cursor, Read, Write},
    ops::Range,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct CheckedObjectFiles {
    pub index: StdBundleFile,
    pub shared: StdBundleFile,
    pub modules: BTreeMap<ModuleId, StdBundleFile>,
}

fn publish_object(root: &Path, bytes: &[u8]) -> Result<StdBundleFile, DriverError> {
    let hash = etas_package_metadata::blake3_hash(bytes);
    let path = PathBuf::from(format!(
        "artifacts/objects/{}.bin",
        hash.strip_prefix("blake3:").expect("object digest")
    ));
    write_file(&root.join(&path), bytes)?;
    Ok(StdBundleFile {
        path,
        hash,
        base: None,
    })
}

pub(super) fn publish(
    root: &Path,
    archive: LibraryObjectArchive,
) -> Result<CheckedObjectFiles, DriverError> {
    let index = publish_object(root, &archive.index.encode().map_err(invalid)?)?;
    let shared = publish_object(root, &archive.shared)?;
    let modules = archive
        .modules
        .into_iter()
        .map(|(id, bytes)| Ok((id, publish_object(root, &bytes)?)))
        .collect::<Result<_, DriverError>>()?;
    Ok(CheckedObjectFiles {
        index,
        shared,
        modules,
    })
}

impl LoadedStdSdk {
    pub(crate) fn object_index(
        &self,
        usage: ObjectUse,
    ) -> Result<Arc<LibraryObjectIndex>, DriverError> {
        let load = || {
            let bytes = self
                .load_bundle_file(&self.manifest.checked_objects.index)
                .map_err(|e| e.to_string())?;
            LibraryObjectIndex::decode(&bytes)
                .map(Arc::new)
                .map_err(|e| e.to_string())
        };
        if usage == ObjectUse::SingleCompilation && self.object_index.get().is_none() {
            // One-shot projections outlive neither the driver's compilation
            // request nor the SDK selection stage. Do not pin their graph.
            return load().map_err(invalid);
        }
        self.object_index
            .get_or_init(load)
            .as_ref()
            .cloned()
            .map_err(invalid)
    }

    pub(crate) fn assemble_objects(
        &self,
        mut index: Arc<LibraryObjectIndex>,
        definitions: &BTreeSet<HirItemId>,
        profile: &etas_utils::ProfileHandle,
        access: etas_frontend::DiskCacheAccess,
        identity: &str,
        usage: ObjectUse,
    ) -> Result<LibraryHirImage, DriverError> {
        // The selected definition set is closed. A one-shot reader
        // needs the page directory and descriptor identities, but will never
        // re-project this dependency graph. Keep shared indexes intact.
        let identities = if usage == ObjectUse::SingleCompilation
            && index.has_definition_pages()
            && let Some(directory) = Arc::get_mut(&mut index)
        {
            directory.dependencies = Arc::default();
            // The authenticated declaration maps are passed through verbatim
            // by the decoder. Move them when this index has its last owner.
            Some((
                std::mem::take(&mut directory.declarations),
                std::mem::take(&mut directory.methods),
            ))
        } else {
            None
        };
        let mut image =
            self.decode_objects(&index, definitions, profile, access, identity, usage)?;
        drop(index);
        if let Some((declarations, methods)) = identities {
            profile.counter(
                "std.definition_pages.moved_declarations",
                declarations.len() as u64,
            );
            profile.counter("std.definition_pages.moved_methods", methods.len() as u64);
            image.declarations = declarations;
            image.methods = methods;
        }
        // Explicit eager baseline in the memory diagnostic binary only.
        #[cfg(feature = "compiler-memory")]
        if std::env::var_os("ETAS_SDK_FULL_TYPES").is_some_and(|value| value == "1") {
            profile.counter("std.type_pages.force_all", 1);
            for row in image.type_store.iter() {
                std::hint::black_box(row);
            }
            for layout in image.types.enum_layouts.iter() {
                std::hint::black_box(layout);
            }
        }
        Ok(image)
    }
    fn decode_objects(
        &self,
        index: &LibraryObjectIndex,
        definitions: &BTreeSet<HirItemId>,
        profile: &etas_utils::ProfileHandle,
        access: etas_frontend::DiskCacheAccess,
        identity: &str,
        usage: ObjectUse,
    ) -> Result<LibraryHirImage, DriverError> {
        let _load = profile.span("std.load_module_objects", "std");
        let selected = index.selected_modules(definitions);
        let objects = &self.manifest.checked_objects;
        // A v5 module is itself an indexed, compressed pack. Repacking
        // these bytes would force unrelated definitions into memory on every
        // incremental miss. Legacy objects retain the original pack policy.
        if index.has_definition_pages() {
            let _decode = profile.span("std.assemble_checked_objects", "std");
            let mut bytes = 0;
            let modules = selected.iter().map(|id| -> Result<_, DriverError> {
                let object = objects
                    .modules
                    .get(id)
                    .ok_or_else(|| invalid("missing checked module file"))?;
                let data = if object.base.is_some() {
                    self.load_bundle_file(object)?
                } else {
                    let path = super::load::relative_file(&self.root, &object.path)?;
                    let file =
                        fs::File::open(&path).map_err(|source| DriverError::Io { path, source })?;
                    index
                        .read_selected_definitions(*id, definitions, file)
                        .map_err(invalid)?
                };
                bytes += data.len();
                Ok(data)
            });
            let (image, shared_bytes) = if index.has_shared_pages() && objects.shared.base.is_none()
            {
                let path = super::load::relative_file(&self.root, &objects.shared.path)?;
                let file =
                    fs::File::open(&path).map_err(|source| DriverError::Io { path, source })?;
                // Each selected range is checked against the authenticated
                // index, including the independently compressed type pages.
                LibraryHirImage::from_indexed_objects(
                    file,
                    index,
                    modules,
                    definitions,
                    profile,
                    usage,
                )
                .map_err(invalid)?
            } else {
                let shared = self.load_bundle_file(&objects.shared)?;
                let len = shared.len();
                let image = LibraryHirImage::from_verified_objects_for(
                    shared,
                    index,
                    modules,
                    definitions,
                    profile,
                    usage,
                )
                .map_err(invalid)?;
                (image, len)
            };
            bytes += shared_bytes;
            profile.counter("std.object_pack_cache_hit", 0);
            profile.counter("std.loaded_body_modules", selected.len() as u64);
            profile.counter("std.loaded_body_bytes", bytes as u64);
            profile.counter("std.loaded_canonical_objects", 1 + selected.len() as u64);
            return Ok(image);
        }
        let files = std::iter::once(&objects.shared)
            .chain(selected.iter().map(|id| &objects.modules[id]))
            .collect::<Vec<_>>();
        let cache = if access.can_read() || access.can_write() {
            cache_path(self, identity, &files)
        } else {
            None
        };
        let cached = if access.can_read() {
            let _read = profile.span("std.read_object_pack", "std");
            cache.as_deref().and_then(|path| read_pack(path, &files))
        } else {
            None
        };
        profile.counter("std.object_pack_cache_hit", cached.is_some() as u64);
        profile.counter("std.loaded_body_modules", selected.len() as u64);
        // Transfer ownership into the decoder. The last object releases the
        // verified pack before the checked HIR tree and binding indices grow.
        if let Some(pack) = cached {
            let bytes = Arc::new(pack.bytes);
            let modules = pack
                .ranges
                .into_iter()
                .map(|range| PackedObject {
                    bytes: bytes.clone(),
                    range,
                })
                .collect();
            drop(bytes);
            return assemble(index, definitions, profile, modules);
        }
        if !access.can_write() || cache.is_none() {
            let _decode = profile.span("std.assemble_checked_objects", "std");
            // Authenticate and release one module at a time when no cache
            // pack needs to retain the canonical bytes for publication.
            let shared = self.load_bundle_file(&objects.shared)?;
            let mut bytes = shared.len();
            let modules = files.iter().skip(1).map(|file| {
                self.load_bundle_file(file)
                    .inspect(|page| bytes += page.len())
            });
            let image = LibraryHirImage::from_verified_objects(
                shared,
                index,
                modules,
                definitions,
                profile,
            )
            .map_err(invalid)?;
            profile.counter("std.loaded_body_bytes", bytes as u64);
            profile.counter("std.loaded_canonical_objects", files.len() as u64);
            return Ok(image);
        }
        let cold = {
            let _read = profile.span("std.read_canonical_objects", "std");
            files
                .iter()
                .map(|file| self.load_bundle_file(file))
                .collect::<Result<Vec<_>, _>>()?
        };
        if access.can_write()
            && let Some(path) = cache
        {
            let _publish = profile.span("std.publish_object_pack", "std");
            let _ = write_pack(&path, &cold);
        }
        assemble(index, definitions, profile, cold)
    }
}

struct PackedObject {
    bytes: Arc<Vec<u8>>,
    range: Range<usize>,
}

impl AsRef<[u8]> for PackedObject {
    fn as_ref(&self) -> &[u8] {
        &self.bytes[self.range.clone()]
    }
}

fn assemble(
    index: &LibraryObjectIndex,
    definitions: &BTreeSet<HirItemId>,
    profile: &etas_utils::ProfileHandle,
    objects: Vec<impl AsRef<[u8]>>,
) -> Result<LibraryHirImage, DriverError> {
    profile.counter(
        "std.loaded_body_bytes",
        objects
            .iter()
            .map(|object| object.as_ref().len() as u64)
            .sum(),
    );
    profile.counter("std.loaded_canonical_objects", objects.len() as u64);
    let mut modules = objects.into_iter();
    let shared = modules.next().expect("shared checked SDK object");
    let _decode = profile.span("std.assemble_checked_objects", "std");
    LibraryHirImage::from_checked_objects(shared, index, modules, definitions, profile)
        .map_err(invalid)
}

// The pack contains the whole shared object and whole module objects, never
// the caller's roots, definition filter, ABI projections or linked program.
const MAGIC: &[u8; 8] = b"ETASPK03";
const MAX_PACK_BYTES: u64 = 512 << 20;
const MAX_PACK_COUNT: usize = 64;

fn cache_path(sdk: &LoadedStdSdk, identity: &str, files: &[&StdBundleFile]) -> Option<PathBuf> {
    let root = std::env::var_os("ETAS_STD_CACHE_ROOT")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("XDG_CACHE_HOME")
                .map(PathBuf::from)
                .filter(|root| root.is_absolute())
                .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".cache")))
                .map(|root| root.join("etas/std-objects"))
        })?;
    let mut key = blake3::Hasher::new_derive_key("etas.sdk.object-pack.v3");
    key.update(MAGIC);
    key.update(&sdk.manifest.body_schema.to_le_bytes());
    for field in [
        identity,
        &sdk.manifest.compiler_version,
        &sdk.manifest.native_binding_abi,
        &sdk.manifest.target,
    ]
    .into_iter()
    .chain(files.iter().map(|file| file.hash.as_str()))
    {
        key.update(&(field.len() as u64).to_le_bytes());
        key.update(field.as_bytes());
    }
    Some(root.join(format!("{}.pack", key.finalize().to_hex())))
}

struct Pack {
    bytes: Vec<u8>,
    ranges: Vec<Range<usize>>,
}

fn read_pack(path: &Path, expected: &[&StdBundleFile]) -> Option<Pack> {
    let file = fs::File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    if len > MAX_PACK_BYTES {
        return None;
    }
    let mut bytes = Vec::with_capacity(len as usize + 1);
    file.take(len + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 != len {
        return None;
    }
    let mut input = Cursor::new(bytes.as_slice());
    let mut magic = [0; 8];
    input.read_exact(&mut magic).ok()?;
    if &magic != MAGIC {
        return None;
    }
    let mut number = [0; 8];
    input.read_exact(&mut number).ok()?;
    if u64::from_le_bytes(number) != expected.len() as u64 {
        return None;
    }
    let mut ranges = Vec::with_capacity(expected.len());
    for file in expected {
        input.read_exact(&mut number).ok()?;
        let start = input.position() as usize;
        let end = start.checked_add(usize::try_from(u64::from_le_bytes(number)).ok()?)?;
        let bytes = bytes.get(start..end)?;
        if etas_package_metadata::blake3_hash(bytes) != file.hash {
            return None;
        }
        ranges.push(start..end);
        input.set_position(end as u64);
    }
    (input.position() as usize == bytes.len()).then_some(Pack { bytes, ranges })
}

/// Stage with a unique, exclusively created name. Readers only open published
/// snapshots; writers serialize the capacity check and atomic replacement.
fn write_pack(path: &Path, objects: &[Vec<u8>]) -> io::Result<()> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let size = 16
        + objects
            .iter()
            .map(|object| 8 + object.len() as u64)
            .sum::<u64>();
    if size > MAX_PACK_BYTES {
        return Ok(());
    }
    let dir = path.parent().expect("object cache directory");
    fs::create_dir_all(dir)?;
    let tmp = path.with_extension(format!(
        "{}-{}.tmp",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let mut file = fs::File::create_new(&tmp)?;
    let publish = || -> io::Result<()> {
        file.write_all(MAGIC)?;
        file.write_all(&(objects.len() as u64).to_le_bytes())?;
        for object in objects {
            file.write_all(&(object.len() as u64).to_le_bytes())?;
            file.write_all(object)?;
        }
        drop(file);
        let lock = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(dir.join("objects.lock"))?;
        lock.lock()?;
        prune(dir, path, size)?;
        fs::rename(&tmp, path)
    };
    let result = publish();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}

fn prune(dir: &Path, path: &Path, reserved: u64) -> io::Result<()> {
    let mut entries = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let other = entry.path();
        if other == path
            || other.extension().is_none_or(|ext| ext != "pack")
            || !other.file_stem().is_some_and(|name| {
                let name = name.as_encoded_bytes();
                name.len() == 64 && name.iter().all(u8::is_ascii_hexdigit)
            })
            || !entry.file_type()?.is_file()
        {
            continue;
        }
        let metadata = entry.metadata()?;
        entries.push((metadata.modified()?, other, metadata.len()));
    }
    entries.sort_unstable();
    let mut remaining = MAX_PACK_BYTES - reserved;
    let mut slots = MAX_PACK_COUNT - 1;
    for (_, other, len) in entries.into_iter().rev() {
        if slots == 0 || len > remaining {
            fs::remove_file(other)?;
        } else {
            slots -= 1;
            remaining -= len;
        }
    }
    Ok(())
}
