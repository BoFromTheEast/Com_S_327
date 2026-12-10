use coms327::{
    main_result, random_seed,
    terrain::{render_distances, Map, Traveler, WorldPos, EAST, NORTH, SOUTH, WEST},
};
use std::io::{self, Write};

const USAGE: &str = "Usage: terrain_generation [-s|--seed N] [--at X Y] [--world] [--distances]";

fn main() {
    main_result(|| {
        let mut args = std::env::args().skip(1);
        let mut seed = random_seed();
        let mut position = WorldPos::ORIGIN;
        let (mut world, mut distances) = (false, false);
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "-h" | "--help" => {
                    println!("{USAGE}");
                    return Ok(());
                }
                "-s" | "--seed" => seed = args.next().ok_or("missing seed")?.parse()?,
                "--at" => {
                    position =
                        WorldPos::parse(&args.next().ok_or(USAGE)?, &args.next().ok_or(USAGE)?)
                            .ok_or("coordinates must be integers from -200 to 200")?;
                }
                "--world" => world = true,
                "--distances" => distances = true,
                _ => return Err(USAGE.into()),
            }
        }
        show(seed, position, distances);
        if !world {
            return Ok(());
        }
        println!("World position {position}. Use n/s/e/w, f X Y, or q.");
        let mut lines = io::stdin().lines();
        loop {
            print!("> ");
            io::stdout().flush()?;
            let Some(line) = lines.next().transpose()? else {
                break;
            };
            let words: Vec<_> = line.split_whitespace().collect();
            let next = match words.as_slice() {
                ["q" | "quit"] => break,
                ["n"] => position.offset(NORTH),
                ["s"] => position.offset(SOUTH),
                ["w"] => position.offset(WEST),
                ["e"] => position.offset(EAST),
                ["f", x, y] => WorldPos::parse(x, y),
                ["f"] => {
                    print!("Enter X Y: ");
                    io::stdout().flush()?;
                    let Some(line) = lines.next().transpose()? else {
                        break;
                    };
                    let mut coordinates = line.split_whitespace();
                    match (coordinates.next(), coordinates.next(), coordinates.next()) {
                        (Some(x), Some(y), None) => WorldPos::parse(x, y),
                        _ => None,
                    }
                }
                ["?" | "h"] => {
                    println!("Use n/s/e/w, f X Y, or q.");
                    continue;
                }
                _ => {
                    println!("Use n, s, e, w, f X Y, or q.");
                    continue;
                }
            };
            if let Some(next) = next {
                position = next;
                show(seed, position, distances);
                println!("World position {position}");
            } else {
                println!("Coordinates must stay within -200 to 200.");
            }
        }
        Ok(())
    });
}

fn show(seed: u64, position: WorldPos, distances: bool) {
    let map = Map::generate(seed, position);
    print!(
        "{}",
        map.render(false, |point| (distances && point == map.start)
            .then_some('@'))
    );
    if distances {
        for traveler in [Traveler::Hiker, Traveler::Rival] {
            println!("{traveler:?} distances");
            print!("{}", render_distances(&map.distances(map.start, traveler)));
        }
    }
}
