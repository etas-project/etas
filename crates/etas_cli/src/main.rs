#[cfg(all(feature = "compiler-memory", not(feature = "compiler-lifetimes")))]
mod compiler_memory;
#[cfg(feature = "compiler-lifetimes")]
#[path = "compiler_lifetimes.rs"]
mod compiler_memory;

#[cfg(not(feature = "compiler-memory"))]
// Keep the allocator choice local to the CLI executable. Embedders of
// the compiler libraries retain their own allocation policy.
#[global_allocator]
static ALLOCATOR: Allocator = Allocator;

// Allocation ownership crosses the coordinator and worker queues. Sharing a
// small set of arenas lets the next phase reuse their freed size classes.
#[cfg(not(all(feature = "abc", target_os = "linux", target_env = "gnu")))]
use mimalloc::MiMalloc as Allocator;
#[cfg(all(feature = "abc", target_os = "linux", target_env = "gnu"))]
use tikv_jemallocator::Jemalloc as Allocator;

// SAFETY: This executable links the prefixed allocator only. Its configuration
// symbol points to immutable, NUL-terminated bytes for the process lifetime.
// An explicit _RJEM_MALLOC_CONF setting still takes precedence.
#[cfg(all(feature = "abc", target_os = "linux", target_env = "gnu"))]
#[unsafe(export_name = "_rjem_malloc_conf")]
static MALLOC_CONF: &u8 =
    &b"narenas:4,dirty_decay_ms:50,muzzy_decay_ms:0,metadata_thp:disabled,thp:never\0"[0];

fn main() {
    // Most large allocations in a compiler are transient tables, interval
    // vectors and serialization buffers. Return them directly to the OS
    // instead of retaining them in the arena across compilation phases.
    // This default belongs to the ABC CLI, never to a library or an embedder.
    #[cfg(all(feature = "abc", not(all(target_os = "linux", target_env = "gnu"))))]
    etas_driver::compile::abc::on_first_compilation(|| {
        use libmimalloc_sys::{
            mi_option_arena_max_object_size, mi_option_arena_purge_mult, mi_option_purge_delay,
            mi_option_set_default,
        };
        // Returning a page can depend on the allocating worker processing
        // frees issued by another worker during the previous phase.
        let _ = etas_utils::CompilerExecutor::on_reclaim(|| mimalloc::collect(true));
        // Keep a short reuse window for adjacent passes. Longer arena delays
        // can pin a whole phase's scratch space through the next peak.
        // SAFETY: these public defaults (KiB, milliseconds, multiplier) are
        // set by the CLI before compilation. Explicit mimalloc options take precedence.
        unsafe {
            mi_option_set_default(mi_option_arena_max_object_size, 256);
            mi_option_set_default(mi_option_purge_delay, 10);
            mi_option_set_default(mi_option_arena_purge_mult, 1);
        }
    });
    #[cfg(feature = "compiler-memory")]
    std::process::exit(compiler_memory::run());
    #[cfg(not(feature = "compiler-memory"))]
    std::process::exit(etas_cli::run());
}
