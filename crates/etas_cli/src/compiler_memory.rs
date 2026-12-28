//! Diagnostic build only. Write boundaries as they happen, so the measuring
//! process never retains the pass history or any references to compiler data.
use crate::Allocator;
use etas_utils::compiler_memory::{self, Event};
#[cfg(not(all(feature = "abc", target_os = "linux", target_env = "gnu")))]
use mimalloc::usable_size;
use std::{
    alloc::{GlobalAlloc, Layout},
    cell::RefCell,
    fs::File,
    io::{self, BufWriter, Write},
    sync::atomic::{AtomicU64, Ordering::Relaxed},
    time::SystemTime,
};
#[cfg(all(feature = "abc", target_os = "linux", target_env = "gnu"))]
use tikv_jemallocator::usable_size;

#[global_allocator]
static ALLOCATOR: Meter = Meter;
struct Meter;
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);
static CAPACITY: AtomicU64 = AtomicU64::new(0);
static TOTAL: AtomicU64 = AtomicU64::new(0);
static BLOCKS: AtomicU64 = AtomicU64::new(0);

fn change(old: usize, new: usize, old_capacity: usize, new_capacity: usize) {
    let delta = (new as u64).wrapping_sub(old as u64);
    let previous = LIVE.fetch_add(delta, Relaxed);
    CAPACITY.fetch_add(
        (new_capacity as u64).wrapping_sub(old_capacity as u64),
        Relaxed,
    );
    if new > 0 {
        TOTAL.fetch_add(new as u64, Relaxed);
        PEAK.fetch_max(previous.wrapping_add(delta), Relaxed);
    }
}

// SAFETY: Every allocation operation delegates to the same CLI allocator
// with the caller's original layout. Only query capacity on a live allocation.
// Accounting uses allocation-free atomics even during process initialization.
unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let p = unsafe { Allocator.alloc(layout) };
        if !p.is_null() {
            BLOCKS.fetch_add(1, Relaxed);
            change(0, layout.size(), 0, unsafe { usable_size(p) });
        }
        p
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let p = unsafe { Allocator.alloc_zeroed(layout) };
        if !p.is_null() {
            BLOCKS.fetch_add(1, Relaxed);
            change(0, layout.size(), 0, unsafe { usable_size(p) });
        }
        p
    }

    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        BLOCKS.fetch_sub(1, Relaxed);
        change(layout.size(), 0, unsafe { usable_size(p) }, 0);
        unsafe { Allocator.dealloc(p, layout) }
    }

    unsafe fn realloc(&self, p: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let capacity = unsafe { usable_size(p) };
        let q = unsafe { Allocator.realloc(p, layout, size) };
        if !q.is_null() {
            change(layout.size(), size, capacity, unsafe { usable_size(q) });
        }
        q
    }
}

thread_local! {
    static OUTPUT: RefCell<Option<BufWriter<File>>> = const { RefCell::new(None) };
}

fn record(event: Event) {
    let (kind, name, value) = match event {
        Event::Enter(name) => ("enter", name, 0),
        Event::Leave(name) => ("leave", name, 0),
        Event::Count(name, value) => ("count", name, value),
    };
    let time = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_micros();
    let live = LIVE.load(Relaxed);
    let peak = PEAK.swap(live, Relaxed).max(live);
    OUTPUT.with_borrow_mut(|writer| {
        if let Some(writer) = writer {
            writeln!(
                writer,
                "{time},{kind},{name},{value},{live},{peak},{},{},{}",
                CAPACITY.load(Relaxed),
                TOTAL.load(Relaxed),
                BLOCKS.load(Relaxed)
            )
            .expect("write compiler memory trace");
        }
    });
}

fn trace(path: std::ffi::OsString) -> io::Result<i32> {
    let mut writer = BufWriter::new(File::options().create_new(true).write(true).open(path)?);
    writeln!(
        writer,
        "unix_us,event,name,value,live,interval_peak,usable,cumulative,blocks"
    )?;
    OUTPUT.set(Some(writer));
    let code = compiler_memory::observe(record, || {
        let _span = compiler_memory::stage("cli");
        etas_cli::run()
    });
    OUTPUT.take().unwrap().flush()?;
    Ok(code)
}

pub(super) fn run() -> i32 {
    match std::env::var_os("ETAS_COMPILER_MEMORY_OUT") {
        Some(path) => trace(path).unwrap_or_else(|error| {
            eprintln!("compiler memory trace failed: {error}");
            1
        }),
        None => etas_cli::run(),
    }
}
