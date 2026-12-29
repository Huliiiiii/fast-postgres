mod bench;

use clap::Parser;

#[derive(Parser)]
#[command(name = "cargo x")]
enum Xtask {
    /// Run independent PostgreSQL benchmark cases in paired, balanced rounds.
    Bench(bench::Args),
}

fn main() -> anyhow::Result<()> {
    let Xtask::Bench(args) = Xtask::parse();
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(bench::run(args))
}
