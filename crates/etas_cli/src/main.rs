#[cfg(feature = "compiler-memory")]
mod compiler_memory;

#[cfg(not(feature = "compiler-memory"))]
// Keep the allocator choice local to the CLI executable. Embedders of
// the compiler libraries retain their own allocation policy.
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() {
    // Most large allocations in a compiler are transient tables, interval
    // vectors and serialization buffers. Return them directly to the OS
    // instead of retaining them in the arena across compilation phases.
    // This default belongs to the ABC CLI, never to a library or an embedder.
    #[cfg(feature = "abc")]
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
