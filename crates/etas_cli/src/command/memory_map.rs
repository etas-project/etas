//! Linux exposes residency and sharing for each mapping in procfs smaps.
use crate::{error::CliError, exit::CliExit};
use serde::Serialize;
use std::{
    collections::BTreeMap,
    fs::File,
    io::{self, BufRead, BufReader, Write},
};

#[derive(Default, Debug, Serialize)]
pub(super) struct Bytes {
    virtual_bytes: u64,
    rss_bytes: u64,
    pss_bytes: u64,
    anonymous_bytes: u64,
    private_dirty_bytes: u64,
}

impl Bytes {
    fn add(&mut self, other: &Self) {
        self.virtual_bytes += other.virtual_bytes;
        self.rss_bytes += other.rss_bytes;
        self.pss_bytes += other.pss_bytes;
        self.anonymous_bytes += other.anonymous_bytes;
        self.private_dirty_bytes += other.private_dirty_bytes;
    }
}

#[derive(Serialize)]
struct Mapping {
    address_range: String,
    permissions: String,
    name: String,
    #[serde(flatten)]
    bytes: Bytes,
}

impl Mapping {
    fn group(&self) -> &'static str {
        match self.name.as_str() {
            "[heap]" => "heap",
            name if name == "[stack]" || name.starts_with("[stack:") => "stack",
            name if name.is_empty()
                || name.starts_with("[anon:")
                || name.starts_with("[anon_shmem:") =>
            {
                "anonymous"
            }
            name if name.starts_with('[') => "kernel_named",
            _ => "file_backed",
        }
    }
}

#[derive(Serialize)]
pub(super) struct MemoryMap {
    pub total: Bytes,
    groups: BTreeMap<&'static str, Bytes>,
    mappings: Vec<Mapping>,
}

pub(super) fn read(pid: u32) -> io::Result<MemoryMap> {
    parse(BufReader::new(File::open(format!("/proc/{pid}/smaps"))?))
}

fn parse(mut reader: impl BufRead) -> io::Result<MemoryMap> {
    let mut line = Vec::new();
    let mut mappings: Vec<Mapping> = Vec::new();
    while reader.read_until(b'\n', &mut line)? != 0 {
        let text = String::from_utf8_lossy(&line);
        let mut fields = text.split_ascii_whitespace();
        let key = fields.next().unwrap_or_default();
        if let Some((start, end)) = key.split_once('-')
            && u64::from_str_radix(start, 16).is_ok()
            && u64::from_str_radix(end, 16).is_ok()
        {
            let permissions = fields.next().unwrap_or_default().to_owned();
            // Skip offset, device, inode without splitting embedded pathname spaces.
            let mut rest = text.trim_end_matches('\n');
            for _ in 0..5 {
                rest = rest
                    .trim_start()
                    .trim_start_matches(|c: char| !c.is_ascii_whitespace());
            }
            mappings.push(Mapping {
                address_range: key.into(),
                permissions,
                name: rest.trim_start().into(),
                bytes: Bytes::default(),
            });
        } else if let Some(mapping) = mappings.last_mut() {
            let counter = match key {
                "Size:" => Some(&mut mapping.bytes.virtual_bytes),
                "Rss:" => Some(&mut mapping.bytes.rss_bytes),
                "Pss:" => Some(&mut mapping.bytes.pss_bytes),
                "Anonymous:" => Some(&mut mapping.bytes.anonymous_bytes),
                "Private_Dirty:" => Some(&mut mapping.bytes.private_dirty_bytes),
                _ => None,
            };
            if let Some(counter) = counter {
                *counter = fields
                    .next()
                    .and_then(|s| s.parse::<u64>().ok())
                    .and_then(|v| v.checked_mul(1024))
                    .filter(|_| fields.next() == Some("kB"))
                    .ok_or_else(|| {
                        io::Error::new(io::ErrorKind::InvalidData, "invalid procfs memory counter")
                    })?;
            }
        }
        line.clear();
    }
    if mappings.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "no process mappings available",
        ));
    }
    let mut total = Bytes::default();
    let mut groups = BTreeMap::<_, Bytes>::new();
    for mapping in &mappings {
        groups
            .entry(mapping.group())
            .or_default()
            .add(&mapping.bytes);
        total.add(&mapping.bytes);
    }
    Ok(MemoryMap {
        total,
        groups,
        mappings,
    })
}

pub(super) fn query(pid: u32, out: &mut dyn Write) -> Result<CliExit, CliError> {
    let map = read(pid).map_err(|source| CliError::Io {
        path: format!("/proc/{pid}/smaps").into(),
        source,
    })?;
    serde_json::to_writer_pretty(
        &mut *out,
        &serde_json::json!({
            "schema": "etas.memory-map.v1", "pid": pid, "map": map,
        }),
    )
    .map_err(|e| CliError::RuntimeState(e.to_string()))?;
    writeln!(out).map_err(|source| CliError::Io {
        path: "<stdout>".into(),
        source,
    })?;
    Ok(CliExit::Success)
}
