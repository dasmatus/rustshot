mod build;
mod cli;
mod error;
mod linker;
mod meta;
mod process;
mod provision;
mod toolchain;

use cli::{print_help, ShotCli};
use error::Result;
use linker::{linker_mode_requested, run_as_linker};
use tracing_subscriber::fmt;

fn main() {
    if linker_mode_requested() {
        if let Err(err) = run_as_linker(std::env::args().skip(1)) {
            eprintln!("{:?}", miette::Report::new(err));
            std::process::exit(1);
        }
        return;
    }

    init_tracing();
    if let Err(err) = run() {
        eprintln!("{:?}", miette::Report::new(err));
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let cli = ShotCli::parse(std::env::args().skip(1))?;
    if cli.help {
        print_help();
        return Ok(());
    }
    build::run_shot(&cli)
}

fn init_tracing() {
    let _ = fmt()
        .without_time()
        .with_writer(std::io::stderr)
        .with_target(false)
        .try_init();
}
