use coms327::{
    main_result, random_seed,
    terminal::{Key, Terminal},
    Rng,
};
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::time::{Duration, Instant};

const WIDTH: usize = 21;
const HEIGHT: usize = 23;
const CELLS: usize = WIDTH * HEIGHT;
const WIN_SCORE: usize = 50;
const TICK: Duration = Duration::from_millis(125);
const DIRECTIONS: [(i16, i16); 4] = [(0, -1), (-1, 0), (0, 1), (1, 0)];
const LAYOUT: [&[u8; WIDTH]; HEIGHT] = [
    b"|||||||||||||||||||||",
    b"|.........|.........|",
    b"|.|||.|||.|.|||.|||.|",
    b"|.|||.|||.|.|||.|||.|",
    b"|...................|",
    b"|.|||.|.|||||.|.|||.|",
    b"|.....|...|...|.....|",
    b"|||||.|||.|.|||.|||||",
    b"    |.|.......|.|    ",
    b"|||||.|.||.||.|.|||||",
    b"|.......|...|.......|",
    b"|||||.|.|...|.|.|||||",
    b"    |.|.|||||.|.|    ",
    b"    |.|.......|.|    ",
    b"|||||...|||||...|||||",
    b"|.........|.........|",
    b"|.|||.|||.|.|||.|||.|",
    b"|...|.....|.....|...|",
    b"||..|.|.|||||.|.|..||",
    b"|.....|...|...|.....|",
    b"|.|||||||.|.|||||||.|",
    b"|...................|",
    b"|||||||||||||||||||||",
];

const PLAYER_START: Point = Point::new(10, 11);
const GHOST_STARTS: [Point; 3] = [Point::new(1, 1), Point::new(1, 2), Point::new(2, 1)];

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct Point(usize);

impl Point {
    const fn new(x: usize, y: usize) -> Self {
        Self(y * WIDTH + x)
    }

    fn offset(self, (dx, dy): (i16, i16)) -> Option<Self> {
        let (x, y) = (
            self.0 as i16 % WIDTH as i16 + dx,
            self.0 as i16 / WIDTH as i16 + dy,
        );
        if (0..WIDTH as i16).contains(&x) && (0..HEIGHT as i16).contains(&y) {
            let point = Self::new(x as usize, y as usize);
            if LAYOUT[point.0 / WIDTH][point.0 % WIDTH] == b'.' {
                return Some(point);
            }
        }
        None
    }

    fn distance(self, other: Self) -> usize {
        (self.0 % WIDTH).abs_diff(other.0 % WIDTH) + (self.0 / WIDTH).abs_diff(other.0 / WIDTH)
    }

    fn neighbors(self) -> impl Iterator<Item = Self> {
        DIRECTIONS
            .into_iter()
            .filter_map(move |direction| self.offset(direction))
    }
}

struct Maze {
    player: Point,
    ghosts: [Point; 3],
    pellets: [bool; CELLS],
    score: usize,
    rng: Rng,
    chase: bool,
}

impl Maze {
    fn new(seed: u64, chase: bool) -> Self {
        let mut pellets = std::array::from_fn(|index| LAYOUT[index / WIDTH][index % WIDTH] == b'.');
        pellets[PLAYER_START.0] = false;
        Self {
            player: PLAYER_START,
            ghosts: GHOST_STARTS,
            pellets,
            score: 0,
            rng: Rng::new(seed),
            chase,
        }
    }

    fn move_player(&mut self, direction: (i16, i16)) -> bool {
        let Some(next) = self.player.offset(direction) else {
            return false;
        };
        self.player = next;
        if self.pellets[next.0] {
            self.pellets[next.0] = false;
            self.score += 1;
        }
        true
    }

    fn move_ghosts(&mut self) {
        for index in 0..self.ghosts.len() {
            let position = self.ghosts[index];
            let blocked = |point: Point| self.ghosts.contains(&point);
            let next = if self.chase {
                astar(position, self.player, blocked)
            } else {
                let choices: Vec<_> = position
                    .neighbors()
                    .filter(|&point| !blocked(point))
                    .collect();
                if choices.is_empty() {
                    None
                } else {
                    Some(choices[self.rng.below(choices.len())])
                }
            };
            if let Some(next) = next {
                self.ghosts[index] = next;
            }
            if self.caught() {
                break;
            }
        }
    }

    fn caught(&self) -> bool {
        self.ghosts.contains(&self.player)
    }

    fn render(&self, color: bool, result: Option<&str>) -> String {
        let mut output = String::new();
        let mut last_color = "";
        for (y, row) in LAYOUT.iter().enumerate() {
            for (x, &tile) in row.iter().enumerate() {
                let point = Point::new(x, y);
                let (glyph, next_color) = if point == self.player {
                    ('C', "\x1b[33m")
                } else if self.ghosts.contains(&point) {
                    ('X', "\x1b[36m")
                } else if self.pellets[point.0] {
                    ('.', "\x1b[32m")
                } else if tile == b'|' {
                    ('|', "\x1b[31m")
                } else {
                    (' ', "\x1b[0m")
                };
                if color && last_color != next_color {
                    output.push_str(next_color);
                    last_color = next_color;
                }
                output.push(glyph);
            }
            output.push('\n');
        }
        if color {
            output.push_str("\x1b[0m");
        }
        if let Some(result) = result {
            output.push_str(&format!("{result}. Final score {}.\n", self.score));
        } else {
            output.push_str(&format!(
                "Hades   Score {}/{}   WASD or arrows   Q quit\n",
                self.score, WIN_SCORE
            ));
        }
        output
    }
}

fn astar(start: Point, goal: Point, blocked: impl Fn(Point) -> bool) -> Option<Point> {
    if start == goal {
        return None;
    }
    let mut queue = BinaryHeap::from([Reverse((start.distance(goal), 0, start))]);
    let mut costs = [usize::MAX; CELLS];
    let mut first_step = [None; CELLS];
    costs[start.0] = 0;
    while let Some(Reverse((_, cost, point))) = queue.pop() {
        if cost != costs[point.0] {
            continue;
        }
        if point == goal {
            return first_step[point.0];
        }
        for next in point.neighbors().filter(|point| !blocked(*point)) {
            if cost + 1 < costs[next.0] {
                costs[next.0] = cost + 1;
                first_step[next.0] = first_step[point.0].or(Some(next));
                queue.push(Reverse((cost + 1 + next.distance(goal), cost + 1, next)));
            }
        }
    }
    None
}

fn main() {
    main_result(|| {
        let mut args = std::env::args().skip(1);
        let mut seed = random_seed();
        let mut chase = false;
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "-h" | "--help" => {
                    println!("Usage: hades [--seed N] [--chase]");
                    return Ok(());
                }
                "-s" | "--seed" => seed = args.next().ok_or("missing seed")?.parse()?,
                "--chase" => chase = true,
                _ => return Err(format!("unrecognized option {arg:?}").into()),
            }
        }
        let terminal = Terminal::new(true)?;
        let mut maze = Maze::new(seed, chase);
        let mut last_tick = Instant::now();
        terminal.show(&maze.render(terminal.interactive(), None))?;
        let result = loop {
            let mut moved = false;
            match terminal.key()? {
                Key::Eof | Key::Char('q' | 'Q') => break "Game ended",
                Key::Up | Key::Char('w') => moved = maze.move_player(DIRECTIONS[0]),
                Key::Left | Key::Char('a') => moved = maze.move_player(DIRECTIONS[1]),
                Key::Down | Key::Char('s') => moved = maze.move_player(DIRECTIONS[2]),
                Key::Right | Key::Char('d') => moved = maze.move_player(DIRECTIONS[3]),
                Key::Char('.' | ' ') if !terminal.interactive() => moved = true,
                _ => {}
            }
            if maze.caught() {
                break "A ghost caught you";
            }
            if maze.score >= WIN_SCORE {
                break "You won";
            }
            if (terminal.interactive() && last_tick.elapsed() >= TICK)
                || (!terminal.interactive() && moved)
            {
                maze.move_ghosts();
                last_tick = Instant::now();
                moved = true;
            }
            if maze.caught() {
                break "A ghost caught you";
            }
            if moved {
                terminal.show(&maze.render(terminal.interactive(), None))?;
            }
        };
        terminal.show(&maze.render(terminal.interactive(), Some(result)))?;
        Ok(())
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_star_follows_corridors_and_avoids_other_ghosts() {
        let start = Point::new(1, 1);
        let goal = Point::new(4, 1);
        assert_eq!(astar(start, goal, |_| false), Some(Point::new(2, 1)));
        assert_eq!(
            astar(start, goal, |point| point == Point::new(2, 1)),
            Some(Point::new(1, 2))
        );
        assert_eq!(
            astar(start, goal, |point| point == Point::new(2, 1)
                || point == Point::new(1, 2)),
            None
        );
    }

    #[test]
    fn revisiting_a_corridor_does_not_score_again() {
        let mut maze = Maze::new(1, false);
        assert!(maze.move_player((-1, 0)));
        assert_eq!(maze.score, 1);
        assert!(maze.move_player((1, 0)));
        assert!(maze.move_player((-1, 0)));
        assert_eq!(maze.score, 1);
    }
}
