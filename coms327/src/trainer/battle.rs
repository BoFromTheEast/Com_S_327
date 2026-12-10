use super::monster::{attack, Monster};
use crate::Rng;

pub const PARTY_LIMIT: usize = 6;
const SUPPLIES: u8 = 5;

#[derive(Clone, Copy)]
pub(super) enum Item {
    Potion,
    Revive,
}

pub struct Party {
    pub members: Vec<Monster>,
    pub balls: u8,
    pub potions: u8,
    pub revives: u8,
}

impl Party {
    pub fn new(members: Vec<Monster>) -> Self {
        Self {
            members,
            balls: SUPPLIES,
            potions: SUPPLIES,
            revives: SUPPLIES,
        }
    }

    pub(super) fn use_item(&mut self, item: Item, member: usize) -> Option<String> {
        let monster = self.members.get_mut(member)?;
        let name = match item {
            Item::Potion if self.potions > 0 && monster.hp > 0 && monster.hp < monster.max_hp() => {
                self.potions -= 1;
                monster.hp = (monster.hp + 20).min(monster.max_hp());
                "Potion"
            }
            Item::Revive if self.revives > 0 && monster.hp == 0 => {
                self.revives -= 1;
                monster.hp = (monster.max_hp() / 2).max(1);
                "Revive"
            }
            _ => return None,
        };
        Some(format!("{name} used on {}.", monster.name))
    }

    pub(super) fn restock(&mut self) {
        self.balls = SUPPLIES;
        self.potions = SUPPLIES;
        self.revives = SUPPLIES;
    }

    pub(super) fn heal(&mut self) {
        for member in &mut self.members {
            member.hp = member.max_hp();
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Won,
    Lost,
    Captured,
    Fled,
    Quit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BattleAction {
    Move(usize),
    Potion(usize),
    Revive(usize),
    Switch(usize),
    Capture,
    Flee,
    Quit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Player,
    Opponent,
}

#[derive(Debug, PartialEq, Eq)]
pub enum BattleEvent {
    Attack {
        attacker: Side,
        target_hp: u16,
        message: String,
    },
    HpRestored {
        member: usize,
        hp: u16,
    },
    Switch {
        side: Side,
        index: usize,
    },
}

pub struct Battle<'a> {
    party: &'a mut Party,
    enemies: &'a mut [Monster],
    active: usize,
    opponent: usize,
    wild: bool,
    outcome: Option<Outcome>,
    message: String,
    events: Vec<BattleEvent>,
}

impl<'a> Battle<'a> {
    pub fn new(party: &'a mut Party, enemies: &'a mut [Monster], wild: bool) -> Self {
        let active = party.members.iter().position(|member| member.hp > 0);
        let opponent = enemies.iter().position(|member| member.hp > 0);
        let outcome = match (active, opponent) {
            (None, _) => Some(Outcome::Lost),
            (_, None) => Some(Outcome::Won),
            _ => None,
        };
        Self {
            party,
            enemies,
            active: active.unwrap_or(0),
            opponent: opponent.unwrap_or(0),
            wild,
            outcome,
            message: String::new(),
            events: Vec::new(),
        }
    }

    pub fn player(&self) -> &Monster {
        &self.party.members[self.active]
    }

    pub fn opponent(&self) -> &Monster {
        &self.enemies[self.opponent]
    }

    pub fn party(&self) -> &Party {
        self.party
    }

    pub fn enemies(&self) -> &[Monster] {
        self.enemies
    }

    pub fn active_index(&self) -> usize {
        self.active
    }

    pub fn opponent_index(&self) -> usize {
        self.opponent
    }

    pub fn is_wild(&self) -> bool {
        self.wild
    }

    pub fn outcome(&self) -> Option<Outcome> {
        self.outcome
    }

    pub fn message(&self) -> &str {
        &self.message
    }

    pub fn events(&self) -> &[BattleEvent] {
        &self.events
    }

    pub fn apply(&mut self, action: BattleAction, rng: &mut Rng) {
        if self.outcome.is_some() {
            return;
        }
        self.message.clear();
        self.events.clear();
        match action {
            BattleAction::Move(index) => self.exchange(index, rng),
            BattleAction::Potion(index) => self.use_item(Item::Potion, index, rng),
            BattleAction::Revive(index) => self.use_item(Item::Revive, index, rng),
            BattleAction::Switch(index) => {
                if index != self.active
                    && self
                        .party
                        .members
                        .get(index)
                        .is_some_and(|member| member.hp > 0)
                {
                    self.switch(Side::Player, index);
                    self.strike(Side::Opponent, 0, rng);
                } else {
                    self.log("You cannot switch to that party member.");
                }
            }
            BattleAction::Capture => {
                if !self.wild {
                    self.log("You can only capture wild creatures.");
                } else if self.party.balls == 0 {
                    self.log("You have no capture balls.");
                } else if self.party.members.len() >= PARTY_LIMIT {
                    self.log("Your party is full.");
                } else {
                    self.party.balls -= 1;
                    self.outcome = Some(Outcome::Captured);
                }
            }
            BattleAction::Flee => {
                if !self.wild {
                    self.log("You cannot flee a trainer battle.");
                } else if rng.chance(95) {
                    self.outcome = Some(Outcome::Fled);
                } else {
                    self.log("You could not flee.");
                    self.strike(Side::Opponent, 0, rng);
                }
            }
            BattleAction::Quit => self.outcome = Some(Outcome::Quit),
        }
        if self.outcome.is_none() {
            self.replace_knocked_out();
        }
    }

    fn exchange(&mut self, index: usize, rng: &mut Rng) {
        let Some(player_move) = self.player().moves.get(index) else {
            self.log("Choose a move from the menu.");
            return;
        };
        let player_order = (player_move.priority, self.player().stats[5]);
        let opponent_order = (self.opponent().moves[0].priority, self.opponent().stats[5]);
        let player_first =
            player_order > opponent_order || (player_order == opponent_order && rng.chance(50));
        if player_first {
            self.strike(Side::Player, index, rng);
            if self.opponent().hp > 0 {
                self.strike(Side::Opponent, 0, rng);
            }
        } else {
            self.strike(Side::Opponent, 0, rng);
            if self.player().hp > 0 {
                self.strike(Side::Player, index, rng);
            }
        }
    }

    fn strike(&mut self, side: Side, index: usize, rng: &mut Rng) {
        let (attacker, target) = match side {
            Side::Player => (
                &self.party.members[self.active],
                &mut self.enemies[self.opponent],
            ),
            Side::Opponent => (
                &self.enemies[self.opponent],
                &mut self.party.members[self.active],
            ),
        };
        let message = attack(attacker, target, index, rng);
        let target_hp = target.hp;
        self.log(&message);
        self.events.push(BattleEvent::Attack {
            attacker: side,
            target_hp,
            message,
        });
    }

    fn use_item(&mut self, item: Item, index: usize, rng: &mut Rng) {
        if let Some(message) = self.party.use_item(item, index) {
            self.log(&message);
            self.events.push(BattleEvent::HpRestored {
                member: index,
                hp: self.party.members[index].hp,
            });
            self.strike(Side::Opponent, 0, rng);
        } else {
            self.log("That item cannot be used on this party member.");
        }
    }

    fn switch(&mut self, side: Side, index: usize) {
        let name = match side {
            Side::Player => {
                self.active = index;
                &self.player().name
            }
            Side::Opponent => {
                self.opponent = index;
                &self.opponent().name
            }
        };
        self.log(&format!("{name} joins the battle."));
        self.events.push(BattleEvent::Switch { side, index });
    }

    fn replace_knocked_out(&mut self) {
        if self.opponent().hp == 0 {
            let replacement = self.enemies.iter().position(|monster| monster.hp > 0);
            if let Some(index) = replacement {
                self.switch(Side::Opponent, index);
            } else {
                self.outcome = Some(Outcome::Won);
            }
        }
        if self.player().hp == 0 {
            let replacement = self.party.members.iter().position(|monster| monster.hp > 0);
            if let Some(index) = replacement {
                self.switch(Side::Player, index);
            } else {
                self.outcome = Some(Outcome::Lost);
            }
        }
    }

    fn log(&mut self, message: &str) {
        if !self.message.is_empty() {
            self.message.push('\n');
        }
        self.message.push_str(message);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trainer::monster::Database;

    #[test]
    fn a_knocked_out_creature_cannot_counterattack() {
        let mut rng = Rng::new(7);
        let db = Database::sample();
        let mut player = db.generate(&mut rng, 100);
        player.moves[0].priority = 10;
        player.moves[0].accuracy = 100;
        let hp = player.hp;
        let mut party = Party::new(vec![player]);
        let mut enemies = [db.generate(&mut rng, 1)];
        let mut battle = Battle::new(&mut party, &mut enemies, true);
        battle.apply(BattleAction::Move(0), &mut rng);
        assert_eq!(battle.opponent().hp, 0);
        assert_eq!(battle.player().hp, hp);
        assert_eq!(battle.outcome(), Some(Outcome::Won));
        assert!(matches!(
            battle.events(),
            [BattleEvent::Attack {
                attacker: Side::Player,
                target_hp: 0,
                ..
            }]
        ));
    }

    #[test]
    fn successful_capture_uses_one_ball_and_prevents_more_actions() {
        let mut rng = Rng::new(3);
        let db = Database::sample();
        let mut party = Party::new(vec![db.generate(&mut rng, 1)]);
        let mut enemies = [db.generate(&mut rng, 1)];
        let opponent_hp = enemies[0].hp;
        let mut battle = Battle::new(&mut party, &mut enemies, true);
        battle.apply(BattleAction::Capture, &mut rng);
        battle.apply(BattleAction::Capture, &mut rng);
        assert_eq!(battle.outcome(), Some(Outcome::Captured));
        assert_eq!(battle.party().balls, SUPPLIES - 1);
        assert_eq!(battle.opponent().hp, opponent_hp);
    }

    #[test]
    fn a_trainer_sends_in_the_next_creature_after_a_knockout() {
        let mut rng = Rng::new(11);
        let db = Database::sample();
        let mut player = db.generate(&mut rng, 100);
        player.moves[0].priority = 10;
        player.moves[0].accuracy = 100;
        let mut party = Party::new(vec![player]);
        let mut enemies = [db.generate(&mut rng, 1), db.generate(&mut rng, 1)];
        let reserve_hp = enemies[1].hp;
        let mut battle = Battle::new(&mut party, &mut enemies, false);
        battle.apply(BattleAction::Move(0), &mut rng);
        assert_eq!(battle.outcome(), None);
        assert_eq!(battle.opponent_index(), 1);
        assert_eq!(battle.opponent().hp, reserve_hp);
        assert!(matches!(
            battle.events(),
            [
                BattleEvent::Attack {
                    attacker: Side::Player,
                    target_hp: 0,
                    ..
                },
                BattleEvent::Switch {
                    side: Side::Opponent,
                    index: 1
                }
            ]
        ));
    }

    #[test]
    fn switching_targets_the_incoming_member_and_invalid_items_use_no_turn() {
        let mut rng = Rng::new(3);
        let db = Database::sample();
        let mut party = Party::new(vec![db.generate(&mut rng, 10), db.generate(&mut rng, 10)]);
        let mut enemies = [db.generate(&mut rng, 1)];
        enemies[0].moves[0].accuracy = 100;
        let first_hp = party.members[0].hp;
        let second_hp = party.members[1].hp;
        let mut battle = Battle::new(&mut party, &mut enemies, false);
        battle.apply(BattleAction::Potion(0), &mut rng);
        assert_eq!(battle.party().potions, SUPPLIES);
        assert!(battle.events().is_empty());
        battle.apply(BattleAction::Switch(1), &mut rng);
        assert_eq!(battle.active_index(), 1);
        assert_eq!(battle.party().members[0].hp, first_hp);
        assert!(battle.player().hp < second_hp);
        assert!(matches!(
            battle.events(),
            [
                BattleEvent::Switch {
                    side: Side::Player,
                    index: 1
                },
                BattleEvent::Attack {
                    attacker: Side::Opponent,
                    ..
                }
            ]
        ));
    }
}
