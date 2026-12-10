use coms327::{
    csv::{data_directory, write_row, Table},
    main_result,
};
use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};

const USAGE: &str = "Usage: pokedex [--data-dir DIR] [TABLE [print | --output FILE]]
Tables: pokemon, pokemoves, moves, levelup, pokemon_species, experience,
        pokemonstats, poketypes, stats, types";

fn main() {
    main_result(|| {
        let mut args: Vec<_> = std::env::args().skip(1).collect();
        if args
            .iter()
            .any(|arg| matches!(arg.as_str(), "-h" | "--help"))
        {
            println!("{USAGE}");
            return Ok(());
        }
        let directory = if let Some(index) = args.iter().position(|arg| arg == "--data-dir") {
            if index + 1 == args.len() {
                return Err("missing --data-dir value".into());
            }
            let path = PathBuf::from(args.remove(index + 1));
            args.remove(index);
            Some(path)
        } else {
            data_directory()
        };
        let directory =
            directory.ok_or("CSV directory not found. Pass --data-dir DIR or set POKE327_DATA.")?;
        let args: Vec<_> = args.iter().map(String::as_str).collect();
        if !args.is_empty() {
            return query(&directory, &args);
        }
        println!("{USAGE}\nEnter a table and optionally print, or quit.");
        let mut lines = io::stdin().lines();
        loop {
            print!("> ");
            io::stdout().flush()?;
            let Some(line) = lines.next().transpose()? else {
                break;
            };
            let words: Vec<_> = line.split_whitespace().collect();
            match words.as_slice() {
                [] => {}
                ["exit" | "quit" | "q"] => break,
                _ => {
                    if let Err(error) = query(&directory, &words) {
                        eprintln!("{error}");
                    }
                }
            }
        }
        Ok(())
    });
}

fn query(directory: &Path, args: &[&str]) -> Result<(), Box<dyn std::error::Error>> {
    let (name, export) = match args {
        [name] => (*name, None),
        [name, "print"] => (*name, Some(None)),
        [name, "--output", path] => (*name, Some(Some(*path))),
        _ => return Err(USAGE.into()),
    };
    let (source, default_export) = match name {
        "pokemon" => ("pokemon.csv", "pokemon.csv"),
        "pokemoves" | "pokemon_moves" => ("pokemon_moves.csv", "pokemoves.csv"),
        "moves" => ("moves.csv", "moves.csv"),
        "levelup" => ("pokemon_moves.csv", "levelup.csv"),
        "pokemon_species" | "species" => ("pokemon_species.csv", "species.csv"),
        "experience" => ("experience.csv", "experience.csv"),
        "pokemonstats" | "pokemon_stats" => ("pokemon_stats.csv", "pokemonstats.csv"),
        "poketypes" | "pokemontypes" | "pokemon_types" => ("pokemon_types.csv", "pokemontypes.csv"),
        "stats" => ("stats.csv", "stats.csv"),
        "types" | "type_names" => ("type_names.csv", "type_names.csv"),
        _ => return Err(format!("unknown table {name:?}\n{USAGE}").into()),
    };
    let path = directory.join(source);
    let mut table = Table::open(&path)?;
    let filter = if name == "levelup" {
        Some((table.columns(["pokemon_move_method_id"])?[0], "1"))
    } else if matches!(name, "types" | "type_names") {
        Some((table.columns(["local_language_id"])?[0], "9"))
    } else {
        None
    };
    let mut output: Option<Box<dyn Write>> = match export {
        Some(Some("-")) => Some(Box::new(BufWriter::new(io::stdout().lock()))),
        Some(destination) => {
            let destination = Path::new(destination.unwrap_or(default_export));
            if fs::canonicalize(destination).ok() == Some(fs::canonicalize(&path)?) {
                return Err("choose an output path outside the source CSV file".into());
            }
            Some(Box::new(BufWriter::new(File::create(destination)?)))
        }
        None => None,
    };
    if let Some(output) = &mut output {
        write_row(output, table.header())?;
    }
    let mut count = 0;
    while let Some(row) = table.row()? {
        if filter.is_some_and(|(column, value)| row[column] != value) {
            continue;
        }
        count += 1;
        if let Some(output) = &mut output {
            write_row(output, &row)?;
        }
    }
    if let Some(output) = &mut output {
        output.flush()?;
    } else {
        println!("{name}: {count} rows");
    }
    Ok(())
}
