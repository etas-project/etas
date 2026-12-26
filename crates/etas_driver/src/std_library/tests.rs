use super::*;
use etas_frontend::StandardLibraryMode;
use std::fs;

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root =
            std::env::temp_dir().join(format!("etas-std-driver-{}-{nonce}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let maintained = etas_std::library::source_checkout_manifest()
            .parent()
            .unwrap();
        let version = etas_package::read_manifest(maintained)
            .unwrap()
            .package
            .version;
        fs::write(root.join("etas.toml"), format!("[package]\nname = 'std'\nversion = '{version}'\nedition = '2026'\n[source]\nroot = 'library'\n")).unwrap();
        let read =
            |path: &str| fs::read_to_string(maintained.join("library/std").join(path)).unwrap();
        let collections = read("collections/mod.es");
        // Keep the source fixture small by slicing at declaration boundaries.
        let headers = &collections[..collections.find("public type Map<").unwrap()];
        let iterator = &collections[collections.find("public type Iter<T>").unwrap()..];
        let algorithms = read("collections/algorithms.es");
        let random_access = &algorithms[..algorithms.find("impl Array<T> {").unwrap()];
        let iteration = read("collections/iteration.es");
        let iteration = &iteration[..iteration.find("impl List<T>").unwrap()];
        let collections = format!(
            "{headers}\n{iterator}\n{}\n{}",
            iteration.strip_prefix("module std.collections;").unwrap(),
            random_access
                .strip_prefix("module std.collections;")
                .unwrap()
        );
        let core = format!(
            "{}\n{}",
            read("core/mod.es"),
            read("core/primitives.es")
                .strip_prefix("module std.core;")
                .unwrap()
        );
        let time = read("runtime/time/mod.es");
        let time = &time[..time.find("impl Duration").unwrap()];
        let positions = read("text/positions.es");
        let len = &positions[positions.find("public flow len(").unwrap()
            ..positions.find("public flow is_ascii(").unwrap()];
        let assembly = read("text/assembly.es");
        let join = &assembly[assembly.find("public flow concat(").unwrap()
            ..assembly.find("public flow repeat(").unwrap()];
        let errors = read("runtime/error/complete.es");
        let effects = read("effects/mod.es");
        let error_effect = &effects[effects.find("@std.role(\"std.effects.Error\")").unwrap()
            ..effects.find("@std.role(\"std.effects.Fs\")").unwrap()];
        let index_error = errors
            .lines()
            .find(|line| line.starts_with("public type IndexError ="))
            .unwrap();
        let prelude = read("prelude/mod.es");
        let prelude = prelude
            .lines()
            .filter_map(|line| {
                if line.starts_with("public import std.collections.") {
                    Some("public import std.collections.{Array, List, Iter};")
                } else if line.starts_with("public import std.io.")
                    || line.starts_with("public import std.agent.")
                {
                    None
                } else {
                    Some(line)
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        for (path, source) in [
            ("collections/mod.es", collections),
            ("core/mod.es", core),
            ("option/mod.es", read("option/mod.es")),
            ("result/mod.es", read("result/mod.es")),
            ("runtime/limits/mod.es", read("runtime/limits/mod.es")),
            ("runtime/budget/mod.es", read("runtime/budget/mod.es")),
            ("runtime/time/mod.es", time.into()),
            (
                "effects/mod.es",
                format!("module std.effects;\n{error_effect}"),
            ),
            (
                "runtime/effects/mod.es",
                "module std.runtime.effects; public import std.effects.Error;".into(),
            ),
            (
                "runtime/error/mod.es",
                format!("module std.runtime.error;\n{index_error}"),
            ),
            ("prelude/mod.es", prelude),
            ("text/mod.es", format!("module std.text;\n{len}\n{join}")),
            (
                "text/base.es",
                "module std.text; public flow identity(value: string) -> string { return value; }"
                    .into(),
            ),
        ] {
            let path = root.join("library/std").join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, source).unwrap();
        }
        Self(root)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn manifest_source_root_discovers_new_std_parts_with_canonical_package_and_source_owners() {
    let fixture = Fixture::new();
    let options = DriverOptions {
        cache_mode: crate::DriverCacheMode::Off,
        ..Default::default()
    };
    let check = || {
        check_standard_library_source(
            &options,
            StdLibraryCheckRequest {
                manifest_path: fixture.0.join("etas.toml"),
            },
        )
        .unwrap()
    };
    let before = check();
    assert!(
        before.response.output.checked.is_some(),
        "{:?}",
        before.response.output.diagnostics
    );
    assert_eq!(
        before.response.output.sources.as_ref().unwrap().files.len(),
        13
    );
    fs::write(fixture.0.join("library/std/text/extra.es"), "module std.text; import std.text.len; public flow width(value: string) -> usize { return len(identity(value)); }").unwrap();
    let after = check();
    assert!(
        after.response.output.checked.is_some(),
        "{:?}",
        after.response.output.diagnostics
    );
    assert_eq!(after.manifest.source.root, PathBuf::from("library"));
    assert_eq!(before.definition_origin, after.definition_origin);
    let sources = after.response.output.sources.as_ref().unwrap();
    assert_eq!(sources.files.len(), 14);
    assert_eq!(sources.stable_source_keys.len(), 14);
    let old_sources = before.response.output.sources.as_ref().unwrap();
    for old_file in &old_sources.files {
        let new_file = sources
            .files
            .iter()
            .find(|file| file.path == old_file.path)
            .unwrap();
        let old_key = old_sources
            .stable_source_keys
            .iter()
            .find(|entry| entry.source == old_file.id)
            .unwrap();
        let new_key = sources
            .stable_source_keys
            .iter()
            .find(|entry| entry.source == new_file.id)
            .unwrap();
        assert_eq!(old_key.key, new_key.key);
    }
    let modules = after.response.output.modules.as_ref().unwrap();
    let text = modules
        .modules
        .get(
            modules.by_path[&etas_frontend::ModulePath {
                segments: vec!["std".into(), "text".into()],
            }],
        )
        .unwrap();
    assert!(text.visibility_exports.items.contains_key("width"));
    assert!(
        after
            .response
            .output
            .entry
            .as_ref()
            .unwrap()
            .resolved
            .is_none()
    );
}

#[test]
fn sdk_keeps_public_metadata_checked_bodies_and_sources_together_after_relocation() {
    let options = DriverOptions {
        cache_mode: crate::DriverCacheMode::Off,
        ..Default::default()
    };
    const CHILD_ROOT: &str = "ETAS_STD_SDK_BUILD_TEST_ROOT";
    if let Some(root) = std::env::var_os(CHILD_ROOT) {
        let root = PathBuf::from(root);
        sdk::build_standard_library(
            &options,
            sdk::StdLibraryBuildRequest {
                manifest_path: root.join("etas.toml"),
                out_dir: root.join("second/std"),
            },
        )
        .unwrap();
        return;
    }
    let fixture = Fixture::new();
    fs::write(fixture.0.join("library/std/text/extra.es"), "module std.text; import std.text.len; public flow width(value: string) -> usize { return len(value); } public flow decorate(value: string) -> string { return value + \"!\"; }").unwrap();
    let build = |name| {
        sdk::build_standard_library(
            &options,
            sdk::StdLibraryBuildRequest {
                manifest_path: fixture.0.join("etas.toml"),
                out_dir: fixture.0.join(name),
            },
        )
        .unwrap()
    };
    let first = build("sdk/std");
    let child = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            std::thread::current().name().unwrap(),
            "--nocapture",
        ])
        .env(CHILD_ROOT, &fixture.0)
        .output()
        .unwrap();
    assert!(
        child.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&child.stdout),
        String::from_utf8_lossy(&child.stderr)
    );
    let second = fixture.0.join("second/std");
    let second_manifest: sdk::StdSdkManifest =
        serde_json::from_slice(&fs::read(second.join("manifest.json")).unwrap()).unwrap();
    assert_eq!(first.manifest, second_manifest);
    assert_eq!(
        fs::read(first.out_dir.join(&first.manifest.artifact)).unwrap(),
        fs::read(second.join(&second_manifest.artifact)).unwrap()
    );
    let moved = fixture.0.join("relocated/std");
    fs::create_dir_all(moved.parent().unwrap()).unwrap();
    fs::rename(first.out_dir, &moved).unwrap();
    fs::remove_dir_all(fixture.0.join("library")).unwrap();
    let bytes = fs::read(moved.join(&first.manifest.artifact)).unwrap();
    assert_eq!(
        etas_package_metadata::blake3_hash(&bytes),
        first.manifest.artifact_hash
    );
    assert_eq!(
        etas_package::package_source_payload_hash(&moved).unwrap(),
        first.manifest.source_payload_hash
    );
    let path = moved.join(&first.manifest.artifact);
    let (_, public) = etas_package_metadata::package_metadata_from_artifact(&path, &bytes).unwrap();
    assert_eq!(public.package.name, "std");
    for object in [
        &second_manifest.checked_objects.index,
        &second_manifest.checked_objects.shared,
    ]
    .into_iter()
    .chain(second_manifest.checked_objects.modules.values())
    {
        let bytes = fs::read(moved.join(&object.path)).unwrap();
        assert_eq!(etas_package_metadata::blake3_hash(&bytes), object.hash);
    }
    let sdk = sdk::load_standard_library_sdk(moved.parent().unwrap()).unwrap();
    assert_eq!(sdk.manifest, first.manifest);
    let checked = sdk
        .image()
        .unwrap()
        .clone()
        .into_checked_from_image(&sdk.root)
        .unwrap();
    for name in ["identity", "width", "decorate", "len"] {
        assert!(
            checked.symbols.iter().any(|symbol| symbol.name == name
                && matches!(symbol.def, etas_hir::SymbolDef::Item { .. }))
        );
    }
    assert!(
        checked.sources.sources.iter().all(|source| source
            .path
            .as_ref()
            .unwrap()
            .starts_with(&moved))
    );
}

#[test]
fn artifact_provider_checks_application_imports_against_installed_source_contracts() {
    let fixture = Fixture::new();
    fs::write(
        fixture.0.join("library/std/text/extra.es"),
        r#"module std.text;
public flow echo<T>(value: T) -> T { return value; }
public type Parcel<T> = { value: T };
public enum Reply<T> { Empty, Item(T), Named { value: T }, }
"#,
    )
    .unwrap();
    let options = DriverOptions {
        cache_mode: crate::DriverCacheMode::Off,
        ..Default::default()
    };
    sdk::build_standard_library(
        &options,
        sdk::StdLibraryBuildRequest {
            manifest_path: fixture.0.join("etas.toml"),
            out_dir: fixture.0.join("sdk/std"),
        },
    )
    .unwrap();
    let provider = provider::StdProvider::artifact(Some(&fixture.0.join("sdk"))).unwrap();
    let provider::StdProvider::Artifact(artifact) = &provider else {
        unreachable!()
    };
    assert!(artifact.registry.symbols().all(|symbol| !matches!(
        symbol.implementation,
        Some(etas_std::StdImplementationRef::Source { .. })
    )));
    let reply = artifact
        .registry
        .lookup_qualified(&["std", "text", "Reply"])
        .unwrap();
    assert_eq!(
        artifact
            .registry
            .declaration_key(reply.id)
            .unwrap()
            .package(),
        artifact.sdk.image().unwrap().package
    );
    let named = artifact
        .registry
        .enum_constructor(reply.id, "Named")
        .unwrap();
    assert_eq!(
        artifact.registry.enum_field_names(named.id),
        Some(["value".into()].as_slice())
    );
    let echo = artifact
        .registry
        .lookup_qualified(&["std", "text", "echo"])
        .unwrap();
    assert_eq!(
        artifact
            .registry
            .body_binding(echo.id)
            .unwrap()
            .callable
            .as_declaration()
            .unwrap()
            .package(),
        artifact.sdk.image().unwrap().package
    );
    fs::create_dir_all(fixture.0.join("application")).unwrap();
    fs::write(fixture.0.join("application/etas.toml"), "[package]\nname = 'consumer'\nversion = '0.1.0'\nedition = '2026'\n[source]\nroot = 'src'\n[[bin]]\nname = 'consumer'\nmodule = 'app.main'\nflow = 'main'\n").unwrap();
    let application = fixture.0.join("application/src/app/main.es");
    fs::create_dir_all(application.parent().unwrap()).unwrap();
    let source = "module app.main; import std.text.{identity as keep, echo, join}; flow main(args: Array<string>) -> i32 { let value = keep(echo(join([\"a\", \"b\"], \"\"))); if value == \"ab\" { return 0; } return 1; }";
    fs::write(&application, source).unwrap();
    let options = DriverOptions {
        std_provider: provider,
        ..options
    };
    let response = crate::compile_runnable_project(
        &options,
        LoadProjectRequest {
            paths: vec![application],
            all: false,
            entry_policy: EntryPolicy::Runnable,
            flow: None,
            bin: None,
            source_dependency_mode: SourceDependencyMode::MetadataOnly,
        },
        SnapshotDetailLevel::None,
    )
    .unwrap();
    let output = response.response.output;
    assert!(output.checked.is_some(), "{:?}", output.diagnostics);
    let checked = output.checked.unwrap();
    assert_eq!(
        checked.compile_options.standard_library_mode,
        StandardLibraryMode::Artifact
    );
    assert_eq!(checked.sources.sources.len(), 1);
    assert!(checked.compile_options.standard_library_artifact.is_some());
    assert!(checked.standard_library.is_some());
    let plan = etas_interpreter::Interpreter.plan(&checked, Default::default());
    assert!(plan.plan.is_some(), "{:?}", plan.diagnostics);
}

#[cfg(target_os = "linux")]
#[test]
fn checked_sdk_view_is_reused_without_reusing_the_generic_consumer_link() {
    use std::sync::Arc;
    let fixture = Fixture::new();
    fs::write(
        fixture.0.join("library/std/text/extra.es"),
        "module std.text; public flow echo<T>(value:T) -> T { return value; }",
    )
    .unwrap();
    let mut options = DriverOptions {
        cache_mode: crate::DriverCacheMode::Off,
        profile: etas_utils::ProfileHandle::enabled("compile"),
        ..Default::default()
    };
    let root = fixture.0.join("sdk");
    let built = sdk::install_standard_library(
        &options,
        sdk::StdLibraryBuildRequest {
            manifest_path: fixture.0.join("etas.toml"),
            out_dir: root.join("std"),
        },
        |_| Ok(None),
    )
    .unwrap();
    // This test is the producer. Verify the published queries directly against
    // its output instead of installing an executable receipt on the test runner.
    let mut sdk = sdk::load_standard_library_sdk(&root).unwrap();
    let bytes = fs::read(built.out_dir.join("artifacts/std.queries")).unwrap();
    assert_eq!(
        Some(etas_package_metadata::blake3_hash(&bytes)),
        built.manifest.prepared_queries_hash
    );
    sdk.prepared_queries = Some(sdk::decode_queries(&bytes, None).unwrap());
    options.std_provider = provider::StdProvider::Artifact(
        provider::StdProvider::from_loaded_sdk(sdk, &options.profile).unwrap(),
    );
    let app = fixture.0.join("app");
    fs::create_dir_all(app.join("src/app")).unwrap();
    fs::write(app.join("etas.toml"), "[package]\nname = 'consumer'\nversion = '0.1.0'\nedition = '2026'\n[source]\nroot = 'src'\n[[bin]]\nname = 'consumer'\nmodule = 'app.main'\nflow = 'main'\n").unwrap();
    let compile = |body: &str| {
        let file = app.join("src/app/main.es");
        fs::write(&file, format!("module app.main; import std.text.{{echo}}; flow main(args:Array<string>) -> i32 {{ {body} }}")).unwrap();
        let output = crate::compile_runnable_project(
            &options,
            LoadProjectRequest {
                paths: vec![file],
                all: false,
                entry_policy: EntryPolicy::Runnable,
                flow: None,
                bin: None,
                source_dependency_mode: SourceDependencyMode::MetadataOnly,
            },
            SnapshotDetailLevel::None,
        )
        .unwrap()
        .response
        .output;
        assert!(output.checked.is_some(), "{:?}", output.diagnostics);
        let checked = output.checked.unwrap();
        let plan = etas_interpreter::Interpreter.plan(&checked, Default::default());
        assert!(plan.plan.is_some(), "{:?}", plan.diagnostics);
        checked
    };
    assert!(compile("return 5;").standard_library.is_none());
    // Both types select the same definition closure. An integer would also
    // require its std.core.Index witness and intentionally miss this view.
    let first = compile("if echo(true) { return 7; } return 0;");
    let second = compile(r#"if echo("ok") == "ok" { return 1; } return 0;"#);
    let a = &first.standard_library.as_ref().unwrap().program;
    let b = &second.standard_library.as_ref().unwrap().program;
    assert!(Arc::ptr_eq(a.hir.shared_program(), b.hir.shared_program()));
    assert!(!Arc::ptr_eq(a, b));
    // Both plans built catalogs for the linked bodies. The next queries
    // must hit the corresponding revision without mixing caller bindings.
    for program in [a, b] {
        let catalog = etas_frontend::code::definition::DefinitionCatalog::for_execution_profiled(
            program,
            &options.profile,
        )
        .unwrap();
        assert!(Arc::ptr_eq(catalog.checked_program(), program));
    }
    let report = options.profile.finish_report("ok").unwrap();
    let mut catalogs = report
        .spans
        .iter()
        .rev()
        .filter(|s| s.name == "std.execution_catalog");
    let second_catalog = catalogs.next().unwrap();
    let first_catalog = catalogs.next().unwrap();
    assert_eq!(first_catalog.attrs["reason"], "hit");
    assert_eq!(second_catalog.attrs["reason"], "hit");
    assert_ne!(
        first_catalog.attrs["revision"],
        second_catalog.attrs["revision"]
    );
    assert_eq!(
        report
            .spans
            .iter()
            .filter(|s| s.name == "std.assemble_checked_objects")
            .count(),
        1
    );
    assert_eq!(
        report
            .spans
            .iter()
            .filter(|s| s.name == "std.consumer.link_for_execution")
            .count(),
        2
    );
    assert!(
        report
            .counters
            .iter()
            .any(|c| c.name == "std.checked_view_hit" && c.value == 1)
    );
}
