//! Command-line front end: reads the structure parameters, builds the board
//! and prints a summary (or the whole board as JSON).

use std::io::Read;
use std::process::ExitCode;

use parchiste::{Board, Config};

const USAGE: &str = "\
Usage: parchiste [CONFIG.json | -] [options]

Builds a Parchís board from its structure parameters and prints a summary.
Specify a config file, or `-` to read the config from standard input.

Options (each overrides the config):
  --track-length L      track squares per row
  --hallway-length H    hallway squares
  --goal-is-cell B      true or false
  --safe-gaps LIST      safeGapPattern, e.g. 5,5,7
  --safe-anchor D       safeAnchorDistance
  --start-offset S      startOffset, or `entry` for L - 1
  --json                print the built board as JSON instead of a summary
  -h, --help            show this help

Exit codes: 0 built, 1 the parameters break a rule, 2 bad arguments or config.";

struct CliArgs {
    source: Option<String>,
    json: bool,
    overrides: Vec<(String, String)>,
}

fn parse_args(args: Vec<String>) -> Result<Option<CliArgs>, String> {
    let mut json = false;
    let mut overrides: Vec<(String, String)> = Vec::new();
    let mut source: Option<String> = None;

    let mut it = args.into_iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                println!("{USAGE}");
                return Ok(None);
            }
            "--json" => json = true,
            flag if flag.starts_with("--") => {
                let value = it.next().ok_or_else(|| format!("{flag} needs a value"))?;
                overrides.push((flag.to_string(), value));
            }
            path => {
                if source.replace(path.to_string()).is_some() {
                    return Err("give at most one config file".into());
                }
            }
        }
    }

    Ok(Some(CliArgs {
        source,
        json,
        overrides,
    }))
}

fn load_config(source: Option<String>, overrides: &[(String, String)]) -> Result<Config, String> {
    let path = source.ok_or("a config file or '-' on standard input is required")?;
    let text = if path == "-" {
        let mut buf = String::new();
        std::io::stdin()
            .read_to_string(&mut buf)
            .map_err(|e| format!("reading stdin: {e}"))?;
        buf
    } else {
        std::fs::read_to_string(&path).map_err(|e| format!("reading {path}: {e}"))?
    };
    let mut config = Config::from_json(&text).map_err(|e| format!("config {path}: {e}"))?;
    for (flag, value) in overrides {
        apply(&mut config, flag, value)?;
    }
    Ok(config)
}

fn main() -> ExitCode {
    match run(std::env::args().skip(1).collect()) {
        Ok(code) => code,
        Err(message) => {
            eprintln!("error: {message}\n\n{USAGE}");
            ExitCode::from(2)
        }
    }
}

fn run(args: Vec<String>) -> Result<ExitCode, String> {
    let cli = match parse_args(args)? {
        Some(cli) => cli,
        None => return Ok(ExitCode::SUCCESS),
    };

    let config = load_config(cli.source, &cli.overrides)?;

    match Board::build(&config) {
        Ok(board) => {
            if cli.json {
                let text = serde_json::to_string_pretty(&board).map_err(|e| e.to_string())?;
                println!("{text}");
            } else {
                print_summary(&board);
            }
            Ok(ExitCode::SUCCESS)
        }
        Err(errors) => {
            eprintln!("The board can't be built:");
            for e in errors {
                eprintln!("  - {e}");
            }
            Ok(ExitCode::from(1))
        }
    }
}

fn apply(config: &mut Config, flag: &str, value: &str) -> Result<(), String> {
    let number = || {
        value
            .parse::<usize>()
            .map_err(|_| format!("{flag} needs a whole number, got {value:?}"))
    };
    let b = &mut config.board;
    match flag {
        "--track-length" => b.track_length = number()?,
        "--hallway-length" => b.hallway_length = number()?,
        "--goal-is-cell" => {
            b.goal_is_cell = value
                .parse()
                .map_err(|_| format!("{flag} needs true or false"))?;
        }
        "--safe-gaps" => {
            b.safe_gap_pattern = value
                .split(',')
                .map(|g| g.trim().parse::<usize>())
                .collect::<Result<_, _>>()
                .map_err(|_| format!("{flag} needs numbers separated by commas, got {value:?}"))?;
        }
        "--safe-anchor" => b.safe_anchor_distance = number()?,
        "--start-offset" => {
            b.start_offset = if value == "entry" {
                None
            } else {
                Some(number()?)
            }
        }
        _ => return Err(format!("unknown option {flag}")),
    }
    Ok(())
}

fn print_summary(b: &Board) {
    let (l, g) = (b.track_length(), b.steps_to_goal());
    let (rows, cols) = b.grid_size();
    let hallway = if b.goal_is_cell() {
        format!("hallway {} + goal", b.hallway_length())
    } else {
        format!(
            "hallway {}, the last square is the goal",
            b.hallway_length()
        )
    };
    let offsets: Vec<String> = b.safe_offsets().iter().map(usize::to_string).collect();
    let to_go: Vec<String> = b
        .safe_offsets()
        .iter()
        .map(|o| (g + l - 1 - o).to_string())
        .collect();
    let start = b.start_offset();

    println!(
        "Board: {} players, {} track squares ({l} per row), {} safe",
        b.player_count(),
        b.total_track_squares(),
        b.safe_square_count()
    );
    println!("Grid: {rows} rows × {cols} columns (track {l} + {hallway})");
    println!("Entry to goal: {g} steps");
    println!(
        "Safe squares per row: {} ({} to go)",
        offsets.join(", "),
        to_go.join(", ")
    );
    println!(
        "Start: square {start} of each row{}; {}",
        if start == l - 1 { " (the entry)" } else { "" },
        if b.safe_offsets().contains(&start) {
            "safe"
        } else {
            "not safe"
        }
    );
    println!("Trip from start to goal: {} steps", b.trip_length());
    println!();
    println!(
        "{:>3}  {:<8}  {:>5}  {:>5}",
        "Row", "Player", "Start", "Entry"
    );
    for p in b.players() {
        println!(
            "{:>3}  {:<8}  {:>5}  {:>5}",
            p.index + 1,
            p.name,
            p.start,
            p.entry
        );
    }
}
