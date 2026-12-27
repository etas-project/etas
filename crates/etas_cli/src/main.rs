#[cfg(feature = "compiler-memory")]
mod compiler_memory;

#[cfg(not(feature = "compiler-memory"))]
// Keep the allocator choice local to the CLI executable. Embedders of
// the compiler libraries retain their own allocation policy.
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() {
    #[cfg(feature = "compiler-memory")]
    std::process::exit(compiler_memory::run());
    #[cfg(not(feature = "compiler-memory"))]
    std::process::exit(etas_cli::run());
}
