use clap::Parser;

#[derive(Debug, Parser)]
#[command(name = "hugtak", version, about = "Inspect and parse source projects")]
struct Cli;

fn main() {
    let _ = Cli::parse();
}
