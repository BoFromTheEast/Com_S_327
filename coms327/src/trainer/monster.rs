use crate::{csv::Table, terrain::WorldPos, Rng};
use std::collections::HashMap;
use std::io;
use std::path::Path;

#[derive(Clone)]
pub struct Move {
    pub name: String,
    pub power: u16,
    pub accuracy: u8,
    pub priority: i8,
}

#[derive(Clone)]
struct Species {
    name: String,
    base: [u16; 6],
    learnset: Vec<(u8, usize)>,
}

pub struct Database {
    species: Vec<Species>,
    moves: Vec<Move>,
}

impl Database {
    pub fn load(directory: &Path) -> io::Result<Self> {
        let mut species = Vec::new();
        let mut species_ids = HashMap::new();
        let mut table = Table::open(directory.join("pokemon_species.csv"))?;
        let [id, name] = table.columns(["id", "identifier"])?;
        while let Some(row) = table.row()? {
            species_ids.insert(table.number::<u32>(&row, id)?, species.len());
            species.push(Species {
                name: row[name].clone(),
                base: [50; 6],
                learnset: Vec::new(),
            });
        }
        if species.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "the species catalog is empty",
            ));
        }

        let mut forms = HashMap::new();
        let mut table = Table::open(directory.join("pokemon.csv"))?;
        let [id, species_id, is_default] = table.columns(["id", "species_id", "is_default"])?;
        while let Some(row) = table.row()? {
            if row[is_default] == "1" {
                if let Some(&index) = species_ids.get(&table.number::<u32>(&row, species_id)?) {
                    forms.insert(table.number::<u32>(&row, id)?, index);
                }
            }
        }

        let mut table = Table::open(directory.join("pokemon_stats.csv"))?;
        let [id, stat, base] = table.columns(["pokemon_id", "stat_id", "base_stat"])?;
        while let Some(row) = table.row()? {
            let Some(&index) = forms.get(&table.number::<u32>(&row, id)?) else {
                continue;
            };
            let stat = table.number::<usize>(&row, stat)?;
            if (1..=6).contains(&stat) {
                species[index].base[stat - 1] = table.number::<u16>(&row, base)?.min(255);
            }
        }

        let mut moves = vec![basic_move()];
        let mut move_ids = HashMap::new();
        let mut table = Table::open(directory.join("moves.csv"))?;
        let [id, name, power, accuracy, priority] =
            table.columns(["id", "identifier", "power", "accuracy", "priority"])?;
        while let Some(row) = table.row()? {
            let power = if row[power].is_empty() {
                0
            } else {
                table.number(&row, power)?
            };
            let accuracy = if row[accuracy].is_empty() {
                100
            } else {
                table.number::<u8>(&row, accuracy)?.min(100)
            };
            move_ids.insert(table.number::<u32>(&row, id)?, moves.len());
            moves.push(Move {
                name: row[name].clone(),
                power,
                accuracy,
                priority: table.number(&row, priority)?,
            });
        }

        let mut table = Table::open(directory.join("pokemon_moves.csv"))?;
        let [id, method, level, mv] =
            table.columns(["pokemon_id", "pokemon_move_method_id", "level", "move_id"])?;
        while let Some(row) = table.row()? {
            if row[method] != "1" {
                continue;
            }
            let Some(&index) = forms.get(&table.number::<u32>(&row, id)?) else {
                continue;
            };
            let Some(&mv) = move_ids.get(&table.number::<u32>(&row, mv)?) else {
                continue;
            };
            let level = table.number::<u8>(&row, level)?.clamp(1, 100);
            species[index].learnset.push((level, mv));
        }
        for kind in &mut species {
            kind.learnset
                .sort_unstable_by_key(|&(level, mv)| (mv, level));
            kind.learnset.dedup_by_key(|(_, mv)| *mv);
            kind.learnset.sort_unstable();
        }
        Ok(Self { species, moves })
    }

    pub fn sample() -> Self {
        let moves = vec![
            basic_move(),
            Move {
                name: "Quick jab".into(),
                power: 35,
                accuracy: 95,
                priority: 1,
            },
            Move {
                name: "Pebble toss".into(),
                power: 55,
                accuracy: 90,
                priority: 0,
            },
            Move {
                name: "Heavy swing".into(),
                power: 70,
                accuracy: 85,
                priority: -1,
            },
            Move {
                name: "Bramble whip".into(),
                power: 50,
                accuracy: 95,
                priority: 0,
            },
            Move {
                name: "Stream burst".into(),
                power: 60,
                accuracy: 90,
                priority: 0,
            },
        ];
        let species = [
            ("Brambletail", [52, 50, 52, 60, 50, 45], 4),
            ("Stoneback", [68, 55, 70, 35, 65, 25], 2),
            ("Reedfin", [52, 45, 45, 64, 55, 61], 5),
            ("Embermoth", [40, 44, 42, 65, 50, 73], 1),
            ("Duskwing", [45, 55, 40, 55, 48, 69], 1),
            ("Glintfox", [50, 63, 41, 58, 48, 67], 3),
            ("Mossbeetle", [65, 49, 64, 48, 62, 33], 4),
            ("Siltcrawler", [54, 55, 60, 50, 51, 45], 5),
        ]
        .into_iter()
        .map(|(name, base, mv)| Species {
            name: name.into(),
            base,
            learnset: vec![(1, 0), (1, mv)],
        })
        .collect();
        Self { species, moves }
    }

    pub fn starter(&self, rng: &mut Rng) -> Monster {
        let kind = &self.species[rng.below(self.species.len())];
        self.make_monster(rng, kind, 1)
    }

    pub fn generate(&self, rng: &mut Rng, level: u8) -> Monster {
        let kind = &self.species[rng.below(self.species.len())];
        let earliest = kind.learnset.first().map_or(1, |&(level, _)| level);
        self.make_monster(rng, kind, level.clamp(earliest, 100))
    }

    fn make_monster(&self, rng: &mut Rng, kind: &Species, level: u8) -> Monster {
        let known = kind
            .learnset
            .partition_point(|(learned, _)| *learned <= level);
        let mut moves = Vec::with_capacity(2);
        if known == 0 {
            moves.push(self.moves[0].clone());
        } else {
            let first = rng.below(known);
            moves.push(self.moves[kind.learnset[first].1].clone());
            if known > 1 {
                let second = rng.below(known - 1);
                let second = if second >= first { second + 1 } else { second };
                moves.push(self.moves[kind.learnset[second].1].clone());
            }
        }
        if moves[0].power == 0 || moves[0].accuracy == 0 {
            if moves
                .get(1)
                .is_some_and(|mv| mv.power > 0 && mv.accuracy > 0)
            {
                moves.swap(0, 1);
            } else {
                moves[0] = basic_move();
            }
        }
        let stats = kind
            .base
            .map(|base| (base + rng.below(16) as u16) * 2 * u16::from(level) / 100 + 5);
        let mut monster = Monster {
            name: kind.name.clone(),
            level,
            stats,
            hp: 0,
            moves,
            shiny: rng.below(8192) == 0,
            female: rng.chance(50),
        };
        monster.stats[0] += u16::from(level) + 5;
        monster.hp = monster.max_hp();
        monster
    }
}

#[derive(Clone)]
pub struct Monster {
    pub name: String,
    pub level: u8,
    pub stats: [u16; 6],
    pub hp: u16,
    pub moves: Vec<Move>,
    pub shiny: bool,
    pub female: bool,
}

impl Monster {
    pub fn max_hp(&self) -> u16 {
        self.stats[0]
    }

    pub fn describe(&self) -> String {
        let [_, attack, defense, special_attack, special_defense, speed] = self.stats;
        let gender = if self.female { "female" } else { "male" };
        let shiny = if self.shiny { " shiny" } else { "" };
        let moves = self
            .moves
            .iter()
            .map(|mv| mv.name.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        format!(
            "{} Lv. {} ({gender}{shiny}) HP {}/{}\n  Atk {attack} Def {defense} SpA {special_attack} SpD {special_defense} Spe {speed}\n  Moves: {moves}",
            self.name, self.level, self.hp, self.max_hp()
        )
    }
}

pub fn level_at(position: WorldPos, rng: &mut Rng) -> u8 {
    let distance = position.distance();
    let (low, high) = if distance <= 200 {
        (1, (distance / 2).max(1))
    } else {
        (((distance - 200) / 2).max(1), 100)
    };
    (low + rng.below(high - low + 1)) as u8
}

pub fn attack(attacker: &Monster, defender: &mut Monster, mv: usize, rng: &mut Rng) -> String {
    let mv = &attacker.moves[mv];
    let result = if !rng.chance(usize::from(mv.accuracy)) {
        "missed".into()
    } else if mv.power == 0 {
        "dealt no damage".into()
    } else {
        let factor = 2 * u32::from(attacker.level) / 5 + 2;
        let damage = factor * u32::from(mv.power) * u32::from(attacker.stats[1])
            / u32::from(defender.stats[2].max(1))
            / 50
            + 2;
        let damage = damage.min(u32::from(defender.hp)) as u16;
        defender.hp -= damage;
        format!("dealt {damage} damage")
    };
    format!("{} used {} and {result}.", attacker.name, mv.name)
}

pub fn exchange(player: &mut Monster, opponent: &mut Monster, mv: usize, rng: &mut Rng) -> String {
    let player_order = (player.moves[mv].priority, player.stats[5]);
    let opponent_order = (opponent.moves[0].priority, opponent.stats[5]);
    let player_first =
        player_order > opponent_order || (player_order == opponent_order && rng.chance(50));
    let (first, second, first_move, second_move) = if player_first {
        (player, opponent, mv, 0)
    } else {
        (opponent, player, 0, mv)
    };
    let mut message = attack(first, second, first_move, rng);
    if second.hp > 0 {
        message.push('\n');
        message.push_str(&attack(second, first, second_move, rng));
    }
    message
}

fn basic_move() -> Move {
    Move {
        name: "Strike".into(),
        power: 40,
        accuracy: 100,
        priority: 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_knocked_out_creature_cannot_counterattack() {
        let mut rng = Rng::new(7);
        let db = Database::sample();
        let mut player = db.generate(&mut rng, 100);
        let mut opponent = db.generate(&mut rng, 1);
        player.moves = vec![basic_move()];
        player.moves[0].priority = 10;
        let hp = player.hp;
        exchange(&mut player, &mut opponent, 0, &mut rng);
        assert_eq!(opponent.hp, 0);
        assert_eq!(player.hp, hp);
    }
}
