use coms327::{
    csv::data_directory,
    main_result, random_seed,
    trainer::{
        game::{self, Mode},
        monster::Database,
        pixel::battle_window,
    },
};
use std::io::{self, IsTerminal};
use std::path::PathBuf;

const USAGE: &str =
    "Usage: poke327 [-s|--seed N] [--numtrainers N] [--data-dir DIR] [--text-battles]
               [--local | --overworld-only | --encounters-only | --simulate [--turns N]]";

fn main() {
    main_result(|| {
        let mut args = std::env::args().skip(1);
        let mut seed = None;
        let mut trainers = None;
        let mut mode = None;
        let mut source = None;
        let mut simulate = false;
        let mut turns = None;
        let mut text_battles = false;
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "-h" | "--help" => {
                    println!("{USAGE}");
                    return Ok(());
                }
                "-s" | "--seed" => seed = Some(args.next().ok_or("missing seed")?.parse()?),
                "--numtrainers" => {
                    let count: usize = args.next().ok_or("missing trainer count")?.parse()?;
                    trainers = Some(count);
                }
                "--data-dir" => {
                    source = Some(PathBuf::from(
                        args.next().ok_or("missing --data-dir value")?,
                    ))
                }
                "--local" | "--overworld-only" | "--encounters-only" | "--simulate"
                    if mode.is_none() =>
                {
                    simulate = arg == "--simulate";
                    mode = Some(match arg.as_str() {
                        "--encounters-only" => Mode::Encounters,
                        "--overworld-only" => Mode::Overworld,
                        _ => Mode::Local,
                    });
                }
                "--turns" => turns = Some(args.next().ok_or("missing turn count")?.parse()?),
                "--text-battles" => text_battles = true,
                value if seed.is_none() && value.bytes().all(|byte| byte.is_ascii_digit()) => {
                    seed = Some(value.parse()?)
                }
                _ => return Err(USAGE.into()),
            }
        }
        let seed = seed.unwrap_or_else(random_seed);
        if turns.is_some() && !simulate {
            return Err("--turns requires --simulate".into());
        }
        if simulate {
            return Ok(game::simulate(seed, trainers.unwrap_or(10), turns)?);
        }
        let mode = mode.unwrap_or(Mode::Battles);
        let database = if mode.has_monsters() {
            Some(match source.or_else(data_directory) {
                Some(directory) => Database::load(&directory)?,
                None => Database::sample(),
            })
        } else {
            None
        };
        if cfg!(target_os = "macos")
            && !text_battles
            && mode == Mode::Battles
            && io::stdin().is_terminal()
            && io::stdout().is_terminal()
        {
            game::play_with_battle_ui(
                seed,
                trainers,
                mode,
                database.as_ref(),
                Some(&mut battle_window),
            )?;
        } else {
            game::play(seed, trainers, mode, database.as_ref())?;
        }
        Ok(())
    });
}
