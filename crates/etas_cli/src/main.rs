// Keep the allocator choice local to the CLI executable. Embedders of
// the compiler libraries retain their own allocation policy.
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() {
    std::process::exit(etas_cli::run());
}
