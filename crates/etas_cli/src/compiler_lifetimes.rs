//! Diagnostic executable only. Tag each allocation by its most recent
//! allocation time. Snapshot logical leases simultaneously and independently.
//! Tags, serialization and the lock perturb memory usage and timings. Do not
//! use this build for release RSS or wall time measurements.
use crate::Allocator;
use etas_utils::compiler_memory::{self, Event, MemoryChange, Operation, Owner};
use std::{
    alloc::{GlobalAlloc, Layout},
    io::Write,
    sync::Mutex,
};
const STAGES: &[&str] = &[
    "startup",
    "sdk.prepared_queries",
    "BuildSourceSetPass",
    "PredeclareProjectSymbolsPass",
    "FinalizeProjectHirPass",
    "ResolvePathsPass",
    "BuildSignatureFactsPass",
    "PrepareBodyTypeEnvironmentPass",
    "hir.freeze_bound_bodies",
    "ReuseTypeBodyFactsPass",
    "FinalizeTypeFactsPass",
    "CompleteTypedAnalysisReachabilityPass",
    "CompleteTypedRuntimeReachabilityPass",
    "RunEffectPipelinePass",
    "effects.cache.match",
    "effects.solve_summaries",
    "solve2",
    "effects.materialize_facts",
    "ValidateResidualBackendSupportPass",
    "AgentEffectLegalityPass",
    "BuildCheckedProjectPass",
    "frontend.release_workspaces",
    "hir.freeze_body_pages",
    "sdk.decode",
    "sdk.link",
    "sdk.link_round",
    "link2",
    "frontend.bind_residual",
    "ValidateChecked",
    "CollectRoots",
    "LowerHirToFir",
    "lower.reopen_blocks",
    "NormalizeEdges",
    "AnalysisBatch",
    "FoldConstants",
    "DeadCode",
    "Gvn",
    "SimplifyValues",
    "VerifyEffects",
    "ConvertClosures",
    "VerifyLowered",
    "CompactValues",
    "PlanAbi",
    "SelectInstructions",
    "AnalyzeMachineLiveness",
    "AllocateSlots",
    "BuildTables",
    "EmitBundle",
    "after",
];
const N: usize = STAGES.len();
const _: () = assert!(N < 256);
#[derive(Clone, Copy)]
struct Snapshot {
    reserved: [usize; Owner::ALL.len()],
    retained: [usize; Owner::ALL.len()],
    sequence: usize,
    total: usize,
    by: [usize; N],
}
impl Snapshot {
    const ZERO: Self = Self {
        reserved: [0; Owner::ALL.len()],
        retained: [0; Owner::ALL.len()],
        sequence: 0,
        total: 0,
        by: [0; N],
    };
}
struct State {
    current: usize,
    live: Snapshot,
    starts: [Snapshot; N],
    peaks: [Snapshot; N],
    active: [bool; N],
}
static STATE: Mutex<State> = Mutex::new(State {
    current: 0,
    live: Snapshot::ZERO,
    starts: [Snapshot::ZERO; N],
    peaks: [Snapshot::ZERO; N],
    active: [false; N],
});
// Only the counter update is inside the allocator lock. In particular,
// formatting and flushing a ledger row may itself allocate.
type Ledger = std::io::BufWriter<std::fs::File>;
static LEDGER: Mutex<Option<Ledger>> = Mutex::new(None);

fn observe_change(change: MemoryChange) {
    let MemoryChange {
        id,
        owner,
        operation,
        before,
        after,
    } = change;
    let mut writer = LEDGER.lock().unwrap();
    let Some(writer) = writer.as_mut() else {
        return;
    };
    let (sequence, stage) = {
        let mut state = STATE.lock().unwrap();
        let i = owner as usize;
        match operation {
            Operation::Retain => state.live.retained[i] = after,
            Operation::Recompute | Operation::Evict | Operation::Reload | Operation::Borrow => (),
            _ => state.live.reserved[i] = state.live.reserved[i] - before + after,
        }
        state.live.sequence += 1;
        (state.live.sequence, STAGES[state.current])
    };
    writeln!(
        writer,
        "{sequence},{stage},{id},{owner:?},{operation:?},{before},{after}"
    )
    .expect("write compiler memory ledger");
}

fn enter(event: Event) {
    if let Event::Count(name, value) = event {
        let mut writer = LEDGER.lock().unwrap();
        if let Some(writer) = writer.as_mut() {
            let (sequence, stage) = {
                let mut state = STATE.lock().unwrap();
                state.live.sequence += 1;
                (state.live.sequence, STAGES[state.current])
            };
            writeln!(writer, "{sequence},{stage},0,{name},Count,0,{value}")
                .expect("write compiler memory counter");
        }
        return;
    }
    let Event::Enter(name) = event else { return };
    let Some(mut step) = STAGES.iter().position(|s| *s == name) else {
        return;
    };
    let mut state = STATE.lock().unwrap();
    if step == state.current && matches!(name, "effects.solve_summaries" | "sdk.link_round") {
        step += 1
    }
    if step <= state.current {
        return;
    }
    state.current = step;
    state.active[step] = true;
    state.starts[step] = state.live;
    state.peaks[step] = state.live;
}
fn account(before: usize, old: usize, new: usize) -> u8 {
    let mut state = STATE.lock().unwrap();
    let current = state.current;
    state.live.by[before] -= old;
    state.live.by[current] += new;
    state.live.total = state.live.total - old + new;
    if state.live.total > state.peaks[current].total {
        state.peaks[current] = state.live;
    }
    current as u8
}
fn tagged(size: usize, align: usize) -> Option<Layout> {
    Layout::from_size_align(size.checked_add(1)?, align).ok()
}
struct Meter;
#[global_allocator]
static GLOBAL: Meter = Meter;
// SAFETY: reserve one byte immediately after the requested range. Allocate,
// reallocate and release using the same extended layout. Callers see only
// the original range. The accounting lock never allocates during normal use.
unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let Some(ext) = tagged(l.size(), l.align()) else {
            return std::ptr::null_mut();
        };
        let p = unsafe { Allocator.alloc(ext) };
        if !p.is_null() {
            unsafe { p.add(l.size()).write(account(0, 0, l.size())) }
        }
        p
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        let Some(ext) = tagged(l.size(), l.align()) else {
            return std::ptr::null_mut();
        };
        let p = unsafe { Allocator.alloc_zeroed(ext) };
        if !p.is_null() {
            unsafe { p.add(l.size()).write(account(0, 0, l.size())) }
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        let tag = unsafe { p.add(l.size()).read() };
        account(tag as usize, l.size(), 0);
        unsafe { Allocator.dealloc(p, tagged(l.size(), l.align()).unwrap()) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        let Some(ext) = tagged(n, l.align()) else {
            return std::ptr::null_mut();
        };
        let tag = unsafe { p.add(l.size()).read() };
        let q = unsafe { Allocator.realloc(p, tagged(l.size(), l.align()).unwrap(), ext.size()) };
        if !q.is_null() {
            unsafe { q.add(n).write(account(tag as usize, l.size(), n)) }
        }
        q
    }
}
pub(super) fn run() -> i32 {
    let Some(path) = std::env::var_os("ETAS_COMPILER_MEMORY_OUT") else {
        return etas_cli::run();
    };
    let create = |p| {
        std::fs::File::options()
            .write(true)
            .create_new(true)
            .open(p)
            .map(Ledger::new)
    };
    let mut events = path.clone();
    events.push(".leases.csv");
    let mut file = create(path).expect("create lifetime trace");
    let mut writer = create(events).expect("create lease ledger");
    writeln!(writer, "sequence,stage,id,owner,operation,before,after").unwrap();
    *LEDGER.lock().unwrap() = Some(writer);
    let code = compiler_memory::observe_capacity(observe_change, || {
        compiler_memory::observe(enter, etas_cli::run)
    });
    let mut ledger = LEDGER.lock().unwrap().take().unwrap();
    ledger.flush().unwrap();
    write!(file, "phase,event,requested,{},sequence", STAGES.join(",")).unwrap();
    for kind in ["lease", "retained"] {
        for name in Owner::ALL {
            write!(file, ",{kind}.{name:?}").unwrap();
        }
    }
    writeln!(file).unwrap();
    for (i, name) in STAGES.iter().enumerate() {
        let (enabled, start, peak) = {
            let s = STATE.lock().unwrap();
            (s.active[i], s.starts[i], s.peaks[i])
        };
        if !enabled {
            continue;
        }
        for (event, snapshot) in [("start", start), ("peak", peak)] {
            assert_eq!(snapshot.total, snapshot.by.iter().sum::<usize>());
            write!(file, "{name},{event},{}", snapshot.total).unwrap();
            for b in snapshot.by {
                write!(file, ",{}", b).unwrap();
            }
            write!(file, ",{}", snapshot.sequence).unwrap();
            for value in snapshot.reserved.into_iter().chain(snapshot.retained) {
                write!(file, ",{value}").unwrap();
            }
            writeln!(file).unwrap();
        }
    }
    file.flush().unwrap();
    code
}
