mod cli;
mod commands;
mod render;

use clap::Parser;

use cli::Cli;

#[tokio::main]
async fn main() {
    // Die silently on a closed pipe (`deenozor ... | head`) instead of panicking.
    #[cfg(unix)]
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }

    let cli = Cli::parse();
    if let Err(error) = commands::run(cli).await {
        eprintln!("deenozor: {error:#}");
        std::process::exit(1);
    }
}
