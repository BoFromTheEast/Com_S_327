pub mod battle;
mod battle_scene;
pub mod game;
pub mod monster;
pub mod pixel;
mod pixel_window;
mod sprites;

use crate::terrain::{
    Direction, Map, Point, Tile, Traveler, WorldPos, CELLS, HEIGHT, NEIGHBORS, WIDTH,
};
use crate::Rng;
use monster::{level_at, Database, Monster};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::fmt::Write;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    Hiker,
    Rival,
    Pacer,
    Wanderer,
    Sentry,
    Explorer,
    Swimmer,
}

impl Kind {
    fn traveler(self) -> Traveler {
        match self {
            Self::Hiker => Traveler::Hiker,
            Self::Swimmer => Traveler::Swimmer,
            _ => Traveler::Rival,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Hiker => "Hiker",
            Self::Rival => "Rival",
            Self::Pacer => "Pacer",
            Self::Wanderer => "Wanderer",
            Self::Sentry => "Sentry",
            Self::Explorer => "Explorer",
            Self::Swimmer => "Swimmer",
        }
    }

    fn glyph(self) -> char {
        match self {
            Self::Hiker => 'h',
            Self::Rival => 'r',
            Self::Pacer => 'p',
            Self::Wanderer => 'w',
            Self::Sentry => 's',
            Self::Explorer => 'e',
            Self::Swimmer => 'm',
        }
    }
}

pub struct Trainer {
    pub kind: Kind,
    pub position: Point,
    direction: Direction,
    pub defeated: bool,
    pub party: Vec<Monster>,
}

pub struct Area {
    pub map: Map,
    pub trainers: Vec<Trainer>,
    queue: BinaryHeap<Reverse<(u64, usize)>>,
    occupied: [Option<usize>; CELLS],
    time: u64,
    rng: Rng,
}

impl Area {
    fn new(seed: u64, world: WorldPos, count: Option<usize>, db: Option<&Database>) -> Self {
        let map = Map::generate(seed, world);
        let mut area = Self {
            map,
            trainers: Vec::new(),
            queue: BinaryHeap::new(),
            occupied: [None; CELLS],
            time: 0,
            rng: Rng::new(world.seed(seed ^ 0x72a3_6811)),
        };
        let count = count.unwrap_or_else(|| {
            let mut count = 7;
            while count < 100 && area.rng.chance(60) {
                count += 1;
            }
            count
        });
        let hiker_dist = area.map.distances(area.map.start, Traveler::Hiker);
        let rival_dist = area.map.distances(area.map.start, Traveler::Rival);
        let mut candidates = Vec::new();
        let mut swimmers = Vec::new();
        let mut hikers = Vec::new();
        for y in 1..HEIGHT - 1 {
            for x in 1..WIDTH - 1 {
                let point = Point::new(x, y);
                if point == area.map.start || area.map.tile(point) == Tile::Entry {
                    continue;
                }
                if area.map.tile(point) == Tile::Water {
                    swimmers.push(point);
                }
                if hiker_dist[point.index()] != u32::MAX {
                    hikers.push(point);
                }
                if rival_dist[point.index()] != u32::MAX {
                    candidates.push(point);
                }
            }
        }
        for slot in 0..count {
            let kind = match slot {
                0 => Kind::Hiker,
                1 => Kind::Rival,
                2 if db.is_some() => Kind::Swimmer,
                _ => [Kind::Pacer, Kind::Wanderer, Kind::Sentry, Kind::Explorer][area.rng.below(4)],
            };
            let choices = match kind {
                Kind::Hiker => &mut hikers,
                Kind::Swimmer => &mut swimmers,
                _ => &mut candidates,
            };
            choices.retain(|point| area.occupied[point.index()].is_none());
            let (kind, choices) = if choices.is_empty() && kind != Kind::Rival {
                candidates.retain(|point| area.occupied[point.index()].is_none());
                (Kind::Explorer, &mut candidates)
            } else {
                (kind, choices)
            };
            if choices.is_empty() {
                break;
            }
            let position = choices.swap_remove(area.rng.below(choices.len()));
            let mut party = Vec::new();
            if let Some(db) = db {
                loop {
                    let level = level_at(world, &mut area.rng);
                    party.push(db.generate(&mut area.rng, level));
                    if party.len() == 6 || !area.rng.chance(60) {
                        break;
                    }
                }
            }
            let index = area.trainers.len();
            area.trainers.push(Trainer {
                kind,
                position,
                direction: NEIGHBORS[area.rng.below(NEIGHBORS.len())],
                defeated: false,
                party,
            });
            area.occupied[position.index()] = Some(index);
            area.queue.push(Reverse((0, index)));
        }
        area
    }

    pub fn render(&self, player: Point, color: bool) -> String {
        self.map.render(color, |point| {
            if point == player {
                Some('@')
            } else {
                self.occupant(point)
                    .map(|index| self.trainers[index].kind.glyph())
            }
        })
    }

    pub fn occupant(&self, point: Point) -> Option<usize> {
        self.occupied[point.index()]
    }

    pub fn teleport(&mut self) -> Point {
        let distances = self.map.distances(self.map.start, Traveler::Player);
        let mut choices = Vec::new();
        for y in 1..HEIGHT - 1 {
            for x in 1..WIDTH - 1 {
                let point = Point::new(x, y);
                if self.occupant(point).is_none() && distances[point.index()] != u32::MAX {
                    choices.push(point);
                }
            }
        }
        choices[self.rng.below(choices.len())]
    }

    pub fn trainer_roster(&self, player: Point) -> Vec<String> {
        let mut trainers: Vec<_> = self
            .trainers
            .iter()
            .map(|trainer| {
                let dx = trainer.position.x() as i16 - player.x() as i16;
                let dy = trainer.position.y() as i16 - player.y() as i16;
                (dx * dx + dy * dy, trainer, dx, dy)
            })
            .collect();
        trainers.sort_by_key(|(distance, _, _, _)| *distance);
        trainers
            .into_iter()
            .map(|(_, trainer, dx, dy)| {
                let east_west = if dx >= 0 { "east" } else { "west" };
                let north_south = if dy >= 0 { "south" } else { "north" };
                let defeated = if trainer.defeated { " (defeated)" } else { "" };
                format!(
                    "{} {}: {} {north_south}, {} {east_west}{defeated}",
                    trainer.kind.glyph(),
                    trainer.kind.name(),
                    dy.abs(),
                    dx.abs()
                )
            })
            .collect()
    }

    fn schedule(&mut self, player: Point, cost: u32) -> Turn {
        self.time += u64::from(cost);
        Turn {
            player,
            time: self.time,
            hiker: self.map.distances(player, Traveler::Hiker),
            rival: self.map.distances(player, Traveler::Rival),
            swimmer: self.map.distances(player, Traveler::Swimmer),
        }
    }

    pub fn advance(&mut self, turn: &Turn, battles: bool) -> Option<usize> {
        while let Some(&Reverse((time, index))) = self.queue.peek() {
            if time >= turn.time {
                break;
            }
            self.queue.pop();
            let trainer = &mut self.trainers[index];
            let from = trainer.position;
            let traveler = trainer.kind.traveler();
            let available = |point: Point| {
                point.interior()
                    && self.map.cost(point, traveler).is_some()
                    && self.map.tile(point) != Tile::Entry
                    && self.occupied[point.index()].is_none()
            };
            let directional = |direction| {
                from.offset(direction)
                    .filter(|&p| p != turn.player && available(p))
            };
            let mut challenge = false;
            let is_wanderer = |point| self.map.tile(point) == self.map.tile(from);
            let next = match trainer.kind {
                Kind::Hiker | Kind::Rival | Kind::Swimmer if !trainer.defeated => {
                    let distances = match trainer.kind {
                        Kind::Hiker => &turn.hiker,
                        Kind::Swimmer => &turn.swimmer,
                        _ => &turn.rival,
                    };
                    let direction_offset = self.rng.below(NEIGHBORS.len());
                    let best = NEIGHBORS
                        .iter()
                        .cycle()
                        .skip(direction_offset)
                        .take(NEIGHBORS.len())
                        .filter_map(|&dir| from.offset(dir))
                        .filter(|&point| point == turn.player || available(point))
                        .filter(|point| distances[point.index()] < distances[from.index()])
                        .min_by_key(|point| distances[point.index()]);
                    if best == Some(turn.player) {
                        challenge = battles;
                        None
                    } else {
                        best
                    }
                }
                Kind::Pacer => {
                    if directional(trainer.direction).is_none() {
                        trainer.direction = (-trainer.direction.0, -trainer.direction.1);
                    }
                    directional(trainer.direction)
                }
                Kind::Sentry => None,
                kind => {
                    let same_region = kind != Kind::Explorer;
                    let allowed = |point| !same_region || is_wanderer(point);
                    let next = directional(trainer.direction).filter(|&point| allowed(point));
                    if next.is_none() {
                        trainer.direction = NEIGHBORS[self.rng.below(NEIGHBORS.len())];
                    }
                    next.or_else(|| directional(trainer.direction).filter(|&point| allowed(point)))
                }
            }
            .unwrap_or(from);
            self.occupied[from.index()] = None;
            self.occupied[next.index()] = Some(index);
            trainer.position = next;
            let cost = self
                .map
                .cost(next, traveler)
                .expect("trainer must stand on traversable terrain");
            self.queue.push(Reverse((time + u64::from(cost), index)));
            if challenge {
                return Some(index);
            }
        }
        None
    }
}

pub struct Turn {
    player: Point,
    time: u64,
    hiker: [u32; CELLS],
    rival: [u32; CELLS],
    swimmer: [u32; CELLS],
}

pub enum Action {
    Moved,
    Blocked,
    Trainer(usize),
}

pub struct World {
    seed: u64,
    count: Option<usize>,
    pub position: WorldPos,
    pub player: Point,
    areas: HashMap<WorldPos, Area>,
}

impl World {
    pub fn new(seed: u64, count: Option<usize>, db: Option<&Database>) -> Self {
        let position = WorldPos::ORIGIN;
        let area = Area::new(seed, position, count, db);
        Self {
            seed,
            count,
            position,
            player: area.map.start,
            areas: HashMap::from([(position, area)]),
        }
    }

    pub fn area(&self) -> &Area {
        &self.areas[&self.position]
    }

    pub fn area_mut(&mut self) -> &mut Area {
        self.areas.get_mut(&self.position).unwrap()
    }

    pub fn walk(&mut self, direction: Direction, db: Option<&Database>, gates: bool) -> Action {
        let Some(destination) = self.player.offset(direction) else {
            return Action::Blocked;
        };
        if let Some(index) = self.area().occupant(destination) {
            return Action::Trainer(index);
        }
        if self
            .area()
            .map
            .cost(destination, Traveler::Player)
            .is_none()
        {
            return Action::Blocked;
        }
        if let Some(side) = self.area().map.exit_direction(destination) {
            if !gates || side != direction {
                return Action::Blocked;
            }
            let position = self
                .position
                .offset(side)
                .expect("gate must lead to a neighboring map");
            self.visit(position, db);
            self.player = self
                .area()
                .map
                .entry((-side.0, -side.1))
                .expect("neighboring gate must align");
        } else {
            self.player = destination;
        }
        Action::Moved
    }

    pub fn visit(&mut self, position: WorldPos, db: Option<&Database>) {
        self.areas
            .entry(position)
            .or_insert_with(|| Area::new(self.seed, position, self.count, db));
        self.position = position;
        self.player = self.area().map.start;
    }

    pub fn advance(&mut self) -> Turn {
        let player = self.player;
        let cost = self
            .area()
            .map
            .cost(player, Traveler::Player)
            .expect("player must stand on traversable terrain");
        self.area_mut().schedule(player, cost)
    }

    pub fn frame(&self, color: bool) -> String {
        let mut output = self.area().render(self.player, color);
        writeln!(
            output,
            "World {}   Player ({}, {})   Trainers {}",
            self.position,
            self.player.x(),
            self.player.y(),
            self.area().trainers.len()
        )
        .unwrap();
        output
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::{EAST, WEST};

    #[test]
    fn crossing_and_revisiting_preserves_trainer_state_without_occupying_entries() {
        let mut world = World::new(31, Some(10), None);
        world.area_mut().trainers[0].defeated = true;
        world.player = world.area().map.entry(EAST).unwrap();
        assert!(matches!(world.walk(EAST, None, true), Action::Moved));
        assert_eq!(world.position.x, 1);
        assert_eq!(world.player, world.area().map.entry(WEST).unwrap());
        assert!(world.area().occupant(world.player).is_none());
        assert!(matches!(world.walk(WEST, None, true), Action::Moved));
        assert!(world.area().trainers[0].defeated);
    }
}
