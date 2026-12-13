use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use std::io::Read;
use wrayclast::parse_item;

#[derive(Parser)]
#[command(name = "wrayclast", version, about = "Path of Exile 2 price checker")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Parse item text from stdin and print it as JSON.
    Parse,
}

fn read_stdin() -> Result<String> {
    let mut s = String::new();
    std::io::stdin()
        .read_to_string(&mut s)
        .context("reading stdin")?;
    Ok(s)
}

fn print<T: serde::Serialize>(v: &T) -> Result<()> {
    println!("{}", serde_json::to_string_pretty(v)?);
    Ok(())
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Parse => print(&parse_item(&read_stdin()?)?),
    }
}
