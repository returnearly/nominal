use std::process::ExitCode;

// mimalloc handles a server's many small, short-lived allocations across threads faster than the system allocator...
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() -> ExitCode {
    let legacy = app::config::legacy::translate(&laravel::config::Env::from_process());

    app::configure().with_envs(legacy).run()
}
