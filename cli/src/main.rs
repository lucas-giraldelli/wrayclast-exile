use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use std::io::Read;
use std::path::PathBuf;
use wrayclast::{parse_item, rates, trade, tray, x11};

const DEFAULT_LEAGUE: &str = "Conquerors of Wraeclast";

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
    /// Search the official trade site for items like the one on stdin.
    Search {
        #[arg(long, default_value = DEFAULT_LEAGUE)]
        league: String,
        /// Include listings without instant buyout (status "available").
        #[arg(long)]
        all_listings: bool,
        /// Comma list of mod indexes and/or pseudo ids (e.g. "0,3,pseudo_total_life").
        #[arg(long)]
        select: Option<String>,
        /// How many listings to fetch (the API returns 10 per fetch call).
        #[arg(long, default_value_t = 20)]
        limit: usize,
        /// Print the query without sending it.
        #[arg(long)]
        dry_run: bool,
    },
    /// Print the pointer position ("X Y") as X11 (Xwayland) sees it.
    Cursor,
    /// Press Ctrl+Alt+C in the focused X11 window (the game's advanced item copy) via XTEST.
    CopyItem,
    /// Tap Ctrl and Alt in the focused X11 window, so the game drops a modifier it thinks is held.
    ReleaseModifiers,
    /// Tray icon showing the hotkey, with "Change hotkey" and "Restart overlay".
    Tray {
        /// The overlay's Quickshell folder (default: the repo's shell/ next to this binary).
        #[arg(long)]
        shell: Option<PathBuf>,
    },
    /// Currency rates to Exalted Orbs from poe.ninja (cached for 30 minutes).
    Rates {
        #[arg(long, default_value = DEFAULT_LEAGUE)]
        league: String,
        /// Ignore the cache.
        #[arg(long)]
        refresh: bool,
    },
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

/// The repo's shell/ folder, found by walking up from the binary (cli/target/release).
fn find_shell_dir() -> Result<PathBuf> {
    let exe = std::env::current_exe()?.canonicalize()?;
    exe.ancestors()
        .map(|d| d.join("shell"))
        .find(|d| d.join("shell.qml").is_file())
        .ok_or_else(|| anyhow::anyhow!("could not find the overlay's shell/ folder: pass --shell"))
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Parse => print(&parse_item(&read_stdin()?)?),
        Command::Search {
            league,
            all_listings,
            select,
            limit,
            dry_run,
        } => {
            let item = parse_item(&read_stdin()?)?;
            let selectors = select.as_deref().map(trade::parse_selectors).transpose()?;
            let stats = trade::select_stats(&item, selectors.as_deref())?;
            let body = trade::build_query(&item, &stats, all_listings)?;
            if dry_run {
                return print(&serde_json::json!({ "selected": stats, "query": body }));
            }
            print(&trade::search(&league, body, stats, limit)?)
        }
        Command::Cursor => {
            let (x, y) = x11::cursor()?;
            println!("{x} {y}");
            Ok(())
        }
        Command::CopyItem => x11::copy_item(),
        Command::ReleaseModifiers => x11::release_modifiers(),
        Command::Tray { shell } => {
            let shell = match shell {
                Some(s) => s,
                None => find_shell_dir()?,
            };
            tray::run(shell)
        }
        Command::Rates { league, refresh } => print(&rates::get(&league, refresh)?),
    }
}
