use clap::{Parser, Subcommand};
use std::process::ExitCode;

/// Product-management tools.
#[derive(Parser)]
#[command(name = "pm", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Check the tickets in the root directory for integrity problems.
    Check,
}

fn main() -> ExitCode {
    match Cli::parse().command {
        Command::Check => check(),
    }
}

/// Prints each problem on its own line; exits 1 if there's any, 2 on an I/O error.
fn check() -> ExitCode {
    let root = pm::root::root_dir();
    let scan = match pm::scan::scan(&root) {
        Ok(scan) => scan,
        Err(e) => {
            eprintln!("pm: can't read {}: {e}", root.display());
            return ExitCode::from(2);
        }
    };
    let problems = pm::check::check(&scan);
    for problem in &problems {
        println!("{problem}");
    }
    if problems.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}
