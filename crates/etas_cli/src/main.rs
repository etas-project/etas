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
    {
        use libmimalloc_sys::{mi_option_arena_max_object_size, mi_option_set_default};
        // SAFETY: a public process option with a positive size in KiB,
        // configured at startup. Explicit mimalloc options take precedence.
        unsafe { mi_option_set_default(mi_option_arena_max_object_size, 512) };
    }
    #[cfg(feature = "compiler-memory")]
    std::process::exit(compiler_memory::run());
    #[cfg(not(feature = "compiler-memory"))]
    std::process::exit(etas_cli::run());
}
