use clap::Parser;
use vibelint::cli::{run, Cli};

fn main() {
    let cli = Cli::parse();
    let code = run(cli);
    std::process::exit(code);
}
