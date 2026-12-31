use clap::Parser;

// Unused until the commands call them.
#[allow(dead_code)]
mod parser;
#[allow(dead_code, unused_imports)]
mod scanner;

#[derive(Parser)]
#[command(version, about)]
struct Cli {}

fn main() {
    Cli::parse();
}
