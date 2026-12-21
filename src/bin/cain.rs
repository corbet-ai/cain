use clap::Parser;

/// cain: Nodes — declared execution nodes (where a run may land), the node
/// registry the cai order consults.
#[derive(Debug, Parser)]
#[command(version = cain::version(), about)]
struct Args;

fn main() {
    let _args = Args::parse();
}
