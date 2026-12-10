use crate::Rng;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, VecDeque};
use std::fmt::Write;

pub const WIDTH: usize = 80;
pub const HEIGHT: usize = 21;
pub const CELLS: usize = WIDTH * HEIGHT;
pub const WORLD_RADIUS: i16 = 200;
pub const UNREACHABLE: u32 = u32::MAX;

pub type Direction = (i16, i16);
pub const NORTH: Direction = (0, -1);
pub const SOUTH: Direction = (0, 1);
pub const WEST: Direction = (-1, 0);
pub const EAST: Direction = (1, 0);
pub const CARDINALS: [Direction; 4] = [NORTH, SOUTH, WEST, EAST];
pub const NEIGHBORS: [Direction; 8] =
    [(-1, -1), NORTH, (1, -1), WEST, EAST, (-1, 1), SOUTH, (1, 1)];

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct WorldPos {
    pub x: i16,
    pub y: i16,
}

impl WorldPos {
    pub const ORIGIN: Self = Self { x: 0, y: 0 };

    pub fn offset(self, (dx, dy): Direction) -> Option<Self> {
        let (x, y) = (self.x.checked_add(dx)?, self.y.checked_add(dy)?);
        ((-WORLD_RADIUS..=WORLD_RADIUS).contains(&x) && (-WORLD_RADIUS..=WORLD_RADIUS).contains(&y))
            .then_some(Self { x, y })
    }

    pub fn distance(self) -> usize {
        usize::from(self.x.unsigned_abs()) + usize::from(self.y.unsigned_abs())
    }

    pub fn parse(x: &str, y: &str) -> Option<Self> {
        Self::ORIGIN.offset((x.parse().ok()?, y.parse().ok()?))
    }

    pub fn seed(self, seed: u64) -> u64 {
        let x = u64::from(self.x as u16);
        let y = u64::from(self.y as u16);
        Rng::new(seed ^ (x << 16 | y)).next_u64()
    }
}

impl std::fmt::Display for WorldPos {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(output, "({}, {})", self.x, self.y)
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Point(usize);

impl Point {
    pub const fn new(x: usize, y: usize) -> Self {
        Self(y * WIDTH + x)
    }

    pub fn index(self) -> usize {
        self.0
    }

    pub fn x(self) -> usize {
        self.0 % WIDTH
    }

    pub fn y(self) -> usize {
        self.0 / WIDTH
    }

    pub fn interior(self) -> bool {
        (1..WIDTH - 1).contains(&self.x()) && (1..HEIGHT - 1).contains(&self.y())
    }

    pub fn offset(self, (dx, dy): Direction) -> Option<Self> {
        let (x, y) = (self.x() as i16 + dx, self.y() as i16 + dy);
        ((0..WIDTH as i16).contains(&x) && (0..HEIGHT as i16).contains(&y))
            .then(|| Self::new(x as usize, y as usize))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Tile {
    Boulder,
    Tree,
    Road,
    Mart,
    Center,
    TallGrass,
    Clearing,
    Mountain,
    Forest,
    Water,
    Gate,
    Entry,
}

impl Tile {
    pub fn glyph(self) -> char {
        match self {
            Self::Boulder => '0',
            Self::Tree => '4',
            Self::Road | Self::Gate | Self::Entry => '#',
            Self::Mart => 'M',
            Self::Center => 'C',
            Self::TallGrass => ':',
            Self::Clearing => '.',
            Self::Mountain => '%',
            Self::Forest => '^',
            Self::Water => '~',
        }
    }

    pub fn color(self) -> &'static str {
        match self {
            Self::Boulder | Self::Mountain => "\x1b[90m",
            Self::Tree | Self::TallGrass | Self::Forest => "\x1b[32m",
            Self::Clearing => "\x1b[92m",
            Self::Road | Self::Entry | Self::Gate => "\x1b[33m",
            Self::Center => "\x1b[31m",
            Self::Mart => "\x1b[35m",
            Self::Water => "\x1b[34m",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Traveler {
    Player,
    Hiker,
    Rival,
    Swimmer,
}

pub struct Map {
    tiles: [Tile; CELLS],
    gates: [Option<Point>; 4],
    pub start: Point,
}

impl Map {
    pub fn generate(seed: u64, world: WorldPos) -> Self {
        let mut rng = Rng::new(world.seed(seed));
        let gates = CARDINALS.map(|direction| gate(seed, world, direction));
        let mut tiles = regions(&mut rng);
        let heights = elevation(&mut rng);
        for (index, tile) in tiles.iter_mut().enumerate() {
            if !Point(index).interior() {
                *tile = Tile::Mountain;
            }
        }

        let start = Point::new(30 + rng.below(20), 7 + rng.below(7));
        tiles[start.0] = Tile::Road;
        for (gate, direction) in gates.into_iter().zip(CARDINALS) {
            if let Some(gate) = gate {
                let entry = gate.offset((-direction.0, -direction.1)).unwrap();
                tiles[gate.0] = Tile::Gate;
                tiles[entry.0] = Tile::Entry;
            }
        }
        for (gate, direction) in gates.into_iter().zip(CARDINALS) {
            if let Some(gate) = gate {
                let entry = gate.offset((-direction.0, -direction.1)).unwrap();
                build_road(&mut tiles, &heights, start, entry);
            }
        }

        let chance = 50usize.saturating_sub(45 * world.distance() / 200).max(5);
        for building in [Tile::Mart, Tile::Center] {
            if world == WorldPos::ORIGIN || rng.chance(chance) {
                place_building(&mut tiles, start, building, &mut rng);
            }
        }
        for object in [Tile::Boulder, Tile::Tree] {
            let mut placed = 0;
            for _ in 0..CELLS {
                if placed >= 10 && !rng.chance(95) {
                    break;
                }
                let point = Point::new(1 + rng.below(WIDTH - 2), 1 + rng.below(HEIGHT - 2));
                if matches!(
                    tiles[point.0],
                    Tile::Clearing | Tile::TallGrass | Tile::Forest | Tile::Mountain
                ) {
                    tiles[point.0] = object;
                    placed += 1;
                }
            }
        }
        Self {
            tiles,
            gates,
            start,
        }
    }

    pub fn tile(&self, point: Point) -> Tile {
        self.tiles[point.0]
    }

    pub fn entry(&self, direction: Direction) -> Option<Point> {
        let side = CARDINALS.iter().position(|side| *side == direction)?;
        self.gates[side]?.offset((-direction.0, -direction.1))
    }

    pub fn exit_direction(&self, point: Point) -> Option<Direction> {
        self.gates
            .iter()
            .position(|gate| *gate == Some(point))
            .map(|index| CARDINALS[index])
    }

    pub fn cost(&self, point: Point, traveler: Traveler) -> Option<u32> {
        let tile = self.tile(point);
        if traveler == Traveler::Swimmer {
            return match tile {
                Tile::Water => Some(7),
                Tile::Road
                    if NEIGHBORS
                        .iter()
                        .filter_map(|dir| point.offset(*dir))
                        .any(|p| self.tile(p) == Tile::Water) =>
                {
                    Some(7)
                }
                _ => None,
            };
        }
        match tile {
            Tile::Road | Tile::Clearing => Some(10),
            Tile::Entry | Tile::Gate if traveler == Traveler::Player => Some(10),
            Tile::Entry => Some(50),
            Tile::Mart | Tile::Center => Some(if traveler == Traveler::Player { 10 } else { 50 }),
            Tile::TallGrass => Some(if traveler == Traveler::Hiker { 15 } else { 20 }),
            Tile::Mountain | Tile::Forest if traveler == Traveler::Hiker && point.interior() => {
                Some(15)
            }
            _ => None,
        }
    }

    pub fn distances(&self, player: Point, traveler: Traveler) -> [u32; CELLS] {
        let mut distances = [UNREACHABLE; CELLS];
        let mut frontier = BinaryHeap::new();
        distances[player.0] = 0;
        frontier.push(Reverse((0, player)));
        while let Some(Reverse((current, point))) = frontier.pop() {
            if distances[point.0] != current {
                continue;
            }
            // Follow reverse edges so the result is the cost of traveling toward the player.
            let step = match self.cost(point, traveler) {
                Some(cost) => cost,
                None if point == player && traveler == Traveler::Swimmer => 7,
                None => continue,
            };
            for neighbor in NEIGHBORS.iter().filter_map(|dir| point.offset(*dir)) {
                if neighbor.interior()
                    && self.cost(neighbor, traveler).is_some()
                    && current + step < distances[neighbor.0]
                {
                    distances[neighbor.0] = current + step;
                    frontier.push(Reverse((current + step, neighbor)));
                }
            }
        }
        distances
    }

    pub fn render(&self, color: bool, mut occupant: impl FnMut(Point) -> Option<char>) -> String {
        let mut output = String::with_capacity(CELLS + HEIGHT);
        let mut current_color = "";
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                let point = Point::new(x, y);
                let tile = self.tile(point);
                let occupant = occupant(point);
                if color {
                    let next_color = if occupant.is_some() {
                        "\x1b[97m"
                    } else {
                        tile.color()
                    };
                    if current_color != next_color {
                        output.push_str(next_color);
                        current_color = next_color;
                    }
                }
                output.push(occupant.unwrap_or_else(|| tile.glyph()));
            }
            output.push('\n');
        }
        if color {
            output.push_str("\x1b[0m");
        }
        output
    }
}

pub fn render_distances(distances: &[u32; CELLS]) -> String {
    let mut output = String::new();
    for row in distances.as_chunks::<WIDTH>().0 {
        for &distance in row {
            if distance == UNREACHABLE {
                output.push_str("   ");
            } else {
                write!(output, " {:02}", distance % 100).unwrap();
            }
        }
        output.push('\n');
    }
    output
}

fn gate(seed: u64, world: WorldPos, direction: Direction) -> Option<Point> {
    let neighbor = world.offset(direction)?;
    let horizontal = direction.0 != 0;
    let edge = WorldPos {
        x: neighbor.x.min(world.x),
        y: neighbor.y.min(world.y),
    };
    let mut rng = Rng::new(edge.seed(seed ^ if horizontal { 0x2ade_6e22 } else { 0xba1e_8e68 }));
    Some(match direction {
        NORTH => Point::new(2 + rng.below(WIDTH - 4), 0),
        SOUTH => Point::new(2 + rng.below(WIDTH - 4), HEIGHT - 1),
        WEST => Point::new(0, 2 + rng.below(HEIGHT - 4)),
        EAST => Point::new(WIDTH - 1, 2 + rng.below(HEIGHT - 4)),
        _ => return None,
    })
}

fn regions(rng: &mut Rng) -> [Tile; CELLS] {
    let mut regions = [None; CELLS];
    let mut queue = VecDeque::new();
    for tile in std::iter::repeat_n(Tile::TallGrass, 4)
        .chain(std::iter::repeat_n(Tile::Clearing, 4))
        .chain([Tile::Mountain, Tile::Forest, Tile::Water, Tile::Water])
    {
        let point = loop {
            let point = Point(rng.below(CELLS));
            if regions[point.0].is_none() {
                break point;
            }
        };
        regions[point.0] = Some(tile);
        queue.push_back(point);
    }
    while let Some(point) = queue.pop_front() {
        for (index, direction) in CARDINALS.into_iter().enumerate() {
            let Some(neighbor) = point.offset(direction) else {
                continue;
            };
            if regions[neighbor.0].is_none() {
                if rng.chance(if index < 2 { 30 } else { 75 }) {
                    regions[neighbor.0] = regions[point.0];
                    queue.push_back(neighbor);
                } else {
                    queue.push_back(point);
                }
            }
        }
    }
    regions.map(Option::unwrap)
}

fn elevation(rng: &mut Rng) -> [u8; CELLS] {
    let seeds: Vec<_> = (0..16)
        .map(|_| (Point(rng.below(CELLS)), 1 + rng.below(200)))
        .collect();
    std::array::from_fn(|index| {
        let point = Point(index);
        let (sum, weight) = seeds.iter().fold((0, 0), |(sum, total), (seed, height)| {
            let distance = point.x().abs_diff(seed.x()) + point.y().abs_diff(seed.y());
            let weight = 1_000 / (1 + distance * distance / 8);
            (sum + height * weight, total + weight)
        });
        (sum / weight) as u8
    })
}

fn build_road(tiles: &mut [Tile; CELLS], heights: &[u8; CELLS], start: Point, goal: Point) {
    let mut costs = [UNREACHABLE; CELLS];
    let mut previous = [start; CELLS];
    let mut frontier = BinaryHeap::new();
    costs[start.0] = 0;
    frontier.push(Reverse((0, start)));
    while let Some(Reverse((cost, point))) = frontier.pop() {
        if point == goal {
            let mut point = goal;
            while point != start {
                if tiles[point.0] != Tile::Entry {
                    tiles[point.0] = Tile::Road;
                }
                point = previous[point.0];
            }
            return;
        }
        if cost != costs[point.0] {
            continue;
        }
        for neighbor in CARDINALS
            .iter()
            .filter_map(|dir| point.offset(*dir))
            .filter(|p| p.interior())
        {
            let step = if matches!(tiles[neighbor.0], Tile::Road | Tile::Entry) {
                1
            } else {
                let edge = neighbor.x() == 1
                    || neighbor.x() == WIDTH - 2
                    || neighbor.y() == 1
                    || neighbor.y() == HEIGHT - 2;
                (1 + u32::from(heights[neighbor.0])) * if edge { 2 } else { 1 }
            };
            if cost + step < costs[neighbor.0] {
                costs[neighbor.0] = cost + step;
                previous[neighbor.0] = point;
                frontier.push(Reverse((cost + step, neighbor)));
            }
        }
    }
}

fn place_building(tiles: &mut [Tile; CELLS], start: Point, building: Tile, rng: &mut Rng) {
    let mut candidates = Vec::new();
    for y in 2..HEIGHT - 2 {
        for x in 2..WIDTH - 2 {
            let base = Point::new(x, y);
            let sites = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|dir| base.offset(dir).unwrap());
            if sites.iter().any(|site| {
                matches!(
                    tiles[site.0],
                    Tile::Road | Tile::Entry | Tile::Center | Tile::Mart
                )
            }) {
                continue;
            }
            let fronts = [
                [(-1, 0), (-1, 1)],
                [(2, 0), (2, 1)],
                [(0, -1), (1, -1)],
                [(0, 2), (1, 2)],
            ];
            let road_sides = fronts.map(|side| {
                side.into_iter()
                    .filter(|dir| {
                        base.offset(*dir)
                            .is_some_and(|p| matches!(tiles[p.0], Tile::Road | Tile::Entry))
                    })
                    .count()
            });
            let frontage = road_sides.into_iter().max().unwrap();
            if frontage > 0 {
                let distance = start.x().abs_diff(x) + start.y().abs_diff(y);
                candidates.push((Reverse(frontage), distance + rng.below(40), sites));
            }
        }
    }
    if let Some((_, _, sites)) = candidates.into_iter().min() {
        for point in sites {
            tiles[point.0] = building;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_join_at_gates_and_every_gate_connects_to_the_road() {
        for seed in 0..8 {
            let origin = Map::generate(seed, WorldPos::ORIGIN);
            let distances = origin.distances(origin.start, Traveler::Player);
            for (side, direction) in CARDINALS.into_iter().enumerate() {
                let neighbor = Map::generate(seed, WorldPos::ORIGIN.offset(direction).unwrap());
                let gate = origin.gates[side].unwrap();
                let opposite = neighbor.gates[side ^ 1].unwrap();
                if direction.0 == 0 {
                    assert_eq!(gate.x(), opposite.x());
                } else {
                    assert_eq!(gate.y(), opposite.y());
                }
                assert_ne!(
                    distances[origin.entry(direction).unwrap().index()],
                    UNREACHABLE
                );
            }
            assert_eq!(
                origin
                    .tiles
                    .iter()
                    .filter(|tile| **tile == Tile::Mart)
                    .count(),
                4
            );
            assert_eq!(
                origin
                    .tiles
                    .iter()
                    .filter(|tile| **tile == Tile::Center)
                    .count(),
                4
            );
        }
        let corner = Map::generate(0, WorldPos { x: -200, y: -200 });
        assert!(corner.entry(NORTH).is_none());
        assert!(corner.entry(WEST).is_none());
    }
}
