use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::Result;
use clap::builder::{PossibleValuesParser, TypedValueParser};
use clap::{Parser, Subcommand, ValueEnum};
use serde::Serialize;

use cain::model::{Health, Node, NodeError, Zone};
use cain::registry;

/// cain: Nodes — declared execution nodes (where a run may land), the node
/// registry the cai order consults.
#[derive(Debug, Parser)]
#[command(name = "cain", version = cain::version(), about)]
struct Cli {
    /// Directory of declared node files (`*.toml`).
    #[arg(long, global = true, default_value = "nodes")]
    nodes: PathBuf,
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Debug, Subcommand)]
enum Cmd {
    /// Query and validate the declared nodes registry.
    Nodes {
        #[command(subcommand)]
        action: NodesCmd,
    },
}

#[derive(Debug, Subcommand)]
enum NodesCmd {
    /// List declared nodes sorted by id.
    List {
        #[arg(long)]
        kind: Option<String>,
        #[arg(long, value_parser = zone_parser())]
        zone: Option<Zone>,
        #[arg(long, value_enum)]
        health: Option<CliHealth>,
        #[arg(long)]
        json: bool,
    },
    /// Show a single declared node by id.
    Show {
        id: String,
        #[arg(long)]
        json: bool,
    },
    /// Load and validate the nodes registry.
    Check {
        #[arg(long)]
        json: bool,
    },
}

/// `--zone` takes exactly the zone names `caiz` owns.
fn zone_parser() -> impl TypedValueParser<Value = Zone> {
    PossibleValuesParser::new(caiz::ALL.map(Zone::as_str)).try_map(|name| name.parse::<Zone>())
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum CliHealth {
    Declared,
    Up,
    Down,
    Draining,
}

impl From<CliHealth> for Health {
    fn from(value: CliHealth) -> Self {
        match value {
            CliHealth::Declared => Health::Declared,
            CliHealth::Up => Health::Up,
            CliHealth::Down => Health::Down,
            CliHealth::Draining => Health::Draining,
        }
    }
}

#[derive(Serialize)]
struct NotFoundError<'a> {
    error: &'static str,
    id: &'a str,
}

#[derive(Serialize)]
struct CheckOk {
    ok: bool,
    count: usize,
}

#[derive(Serialize)]
struct CheckFail<'a> {
    ok: bool,
    errors: &'a [NodeError],
}

fn run(cli: Cli) -> Result<ExitCode> {
    match cli.command {
        Cmd::Nodes { action } => match action {
            NodesCmd::List {
                kind,
                zone,
                health,
                json,
            } => {
                let set = match registry::load(&cli.nodes) {
                    Ok(set) => set,
                    Err(err) => {
                        print_load_error(&err, json)?;
                        return Ok(ExitCode::from(1));
                    }
                };
                let want_health = health.map(Health::from);
                let filtered: Vec<&Node> = set
                    .nodes()
                    .iter()
                    .filter(|n| kind.as_deref().is_none_or(|k| n.kind == k))
                    .filter(|n| zone.is_none_or(|z| n.zone == z))
                    .filter(|n| want_health.is_none_or(|h| n.health == h))
                    .collect();
                if json {
                    println!("{}", serde_json::to_string_pretty(&filtered)?);
                } else {
                    for node in filtered {
                        println!(
                            "{} {} {} {} {}",
                            node.id, node.kind, node.zone, node.capacity, node.health
                        );
                    }
                }
                Ok(ExitCode::SUCCESS)
            }
            NodesCmd::Show { id, json } => {
                let set = match registry::load(&cli.nodes) {
                    Ok(set) => set,
                    Err(err) => {
                        print_load_error(&err, json)?;
                        return Ok(ExitCode::from(1));
                    }
                };
                let Some(node) = set.get(&id) else {
                    if json {
                        let payload = NotFoundError {
                            error: "not-found",
                            id: &id,
                        };
                        eprintln!("{}", serde_json::to_string(&payload)?);
                    } else {
                        eprintln!("not found: {id}");
                    }
                    return Ok(ExitCode::from(1));
                };
                if json {
                    println!("{}", serde_json::to_string_pretty(node)?);
                } else {
                    println!("id: {}", node.id);
                    println!("kind: {}", node.kind);
                    println!("zone: {}", node.zone);
                    println!("capacity: {}", node.capacity);
                    println!("health: {}", node.health);
                }
                Ok(ExitCode::SUCCESS)
            }
            NodesCmd::Check { json } => match registry::load(&cli.nodes) {
                Ok(set) => {
                    let count = set.nodes().len();
                    if json {
                        println!("{}", serde_json::to_string(&CheckOk { ok: true, count })?);
                    } else {
                        println!("ok: {count} nodes");
                    }
                    Ok(ExitCode::SUCCESS)
                }
                Err(err) => {
                    if json {
                        let payload = CheckFail {
                            ok: false,
                            errors: err.errors(),
                        };
                        println!("{}", serde_json::to_string_pretty(&payload)?);
                    } else {
                        eprintln!("{err}");
                    }
                    Ok(ExitCode::from(1))
                }
            },
        },
    }
}

fn print_load_error(err: &cain::model::LoadError, json: bool) -> Result<()> {
    if json {
        eprintln!("{}", serde_json::to_string(err.primary())?);
    } else {
        eprintln!("{err}");
    }
    Ok(())
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(code) => code,
        Err(err) => {
            eprintln!("cain: {err}");
            ExitCode::from(1)
        }
    }
}
