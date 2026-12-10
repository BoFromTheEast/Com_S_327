use super::battle::{Battle, BattleAction, BattleEvent, Outcome, Side, PARTY_LIMIT};
use super::battle_scene::{Canvas, HEIGHT, WIDTH};
use super::monster::Monster;
use super::pixel_window::{Key, Window};
use crate::Rng;
use std::io;
use std::time::{Duration, Instant};

pub fn battle_window(battle: &mut Battle<'_>, rng: &mut Rng) -> io::Result<Option<Outcome>> {
    if let Some(outcome) = battle.outcome() {
        return Ok(Some(outcome));
    }
    let result = Window::open(WIDTH, HEIGHT)
        .and_then(|window| Screen::new(window, battle.is_wild()).run(battle, rng));
    match result {
        Ok(outcome) => Ok(Some(outcome)),
        Err(error) => {
            eprintln!("Pixel battle display unavailable. Continuing in the terminal. {error}");
            Ok(battle.outcome())
        }
    }
}

struct Screen {
    window: Window,
    backdrop: Canvas,
    frame: Canvas,
    wild: bool,
}

impl Screen {
    fn new(window: Window, wild: bool) -> Self {
        Self {
            window,
            backdrop: Canvas::backdrop(wild),
            frame: Canvas { pixels: Vec::new() },
            wild,
        }
    }

    fn run(&mut self, battle: &mut Battle<'_>, rng: &mut Rng) -> Result<Outcome, String> {
        let initial_message = format!("{} entered the battle.", battle.opponent().name);
        let actors = Actors::new(battle);
        let entrance = Instant::now();
        while entrance.elapsed() < Duration::from_millis(240) {
            let offset = (92 - entrance.elapsed().as_millis() as i32 * 92 / 240).max(0);
            let effect = Effect {
                player_shift: (-offset, 0),
                enemy_shift: (offset, 0),
                ..Effect::default()
            };
            if !self.animation_frame(&actors, effect, &initial_message)? {
                return Ok(Outcome::Quit);
            }
        }
        let mut menu = Menu::Actions;
        let mut selected = 0;
        loop {
            let options = menu.options(battle);
            self.draw_arena(&Actors::new(battle), Effect::default());
            let message = if battle.message().is_empty() {
                &initial_message
            } else {
                battle.message()
            };
            self.frame.log(message);
            for (index, option) in options.iter().enumerate() {
                self.frame.option(
                    menu.bounds(index),
                    &option.label,
                    selected == index,
                    option.enabled,
                );
            }
            let keys = if menu == Menu::Actions {
                self.frame.footer("ARROWS  ENTER", "1-2 MOVES   Q QUIT");
                self.present()?
            } else {
                self.frame.footer(menu.prompt(), "ENTER OK   ESC BACK");
                self.present()?
            };
            let mut change = None;
            for key in keys {
                let input = match key {
                    Key::Quit | Key::Closed => return Ok(Outcome::Quit),
                    Key::Back if menu != Menu::Actions => Some(Choice::Menu(menu.parent())),
                    Key::Left | Key::Right | Key::Up | Key::Down => {
                        selected = menu.navigate(selected, options.len(), key);
                        None
                    }
                    Key::Confirm => options
                        .get(selected)
                        .filter(|option| option.enabled)
                        .map(|option| option.choice),
                    Key::Digit(digit) if matches!(menu, Menu::Actions | Menu::Moves) => {
                        usize::from(digit)
                            .checked_sub(1)
                            .filter(|&index| index < battle.player().moves.len())
                            .map(|index| Choice::Action(BattleAction::Move(index)))
                    }
                    Key::Digit(digit) => usize::from(digit)
                        .checked_sub(1)
                        .and_then(|index| options.get(index))
                        .filter(|option| option.enabled)
                        .map(|option| option.choice),
                    Key::Shortcut('p') => Some(Choice::Menu(Menu::Targets(Target::Potion))),
                    Key::Shortcut('r') => Some(Choice::Menu(Menu::Targets(Target::Revive))),
                    Key::Shortcut('s') => Some(Choice::Menu(Menu::Targets(Target::Switch))),
                    Key::Shortcut('b') if self.wild => Some(Choice::Action(BattleAction::Capture)),
                    Key::Shortcut('f') if self.wild => Some(Choice::Action(BattleAction::Flee)),
                    _ => None,
                };
                if input.is_some() {
                    change = input;
                    break;
                }
            }
            match change {
                Some(Choice::Menu(next)) => {
                    menu = next;
                    selected = 0;
                }
                Some(Choice::Action(action)) => {
                    let actors = Actors::new(battle);
                    let incoming_hp: Vec<_> = battle
                        .party()
                        .members
                        .iter()
                        .map(|monster| monster.hp)
                        .collect();
                    battle.apply(action, rng);
                    if !self.animate(battle, actors, &incoming_hp)? {
                        return Ok(battle.outcome().unwrap_or(Outcome::Quit));
                    }
                    if let Some(outcome) = battle.outcome() {
                        return self.finish(battle, outcome);
                    }
                    menu = Menu::Actions;
                    selected = 0;
                }
                None => {}
            }
        }
    }

    fn draw_arena(&mut self, actors: &Actors, effect: Effect) {
        self.frame.pixels.clone_from(&self.backdrop.pixels);
        self.frame.heading(self.wild);
        if actors.enemy.hp > 0 || effect.enemy_flash {
            self.frame
                .sprite(&actors.enemy, false, effect.enemy_shift, effect.enemy_flash);
        }
        if actors.player.hp > 0 || effect.player_flash {
            self.frame.sprite(
                &actors.player,
                true,
                effect.player_shift,
                effect.player_flash,
            );
        }
        if let Some((on_player, spread)) = effect.impact {
            self.frame.impact(on_player, spread);
        }
        if let Some(side) = effect.restore {
            self.frame
                .sparkle(if side == Side::Player { 80 } else { 230 }, 55, 0x8cd9c2);
        }
        self.frame.status(
            &actors.enemy,
            false,
            actors.enemy.hp,
            actors.enemy_count,
            actors.enemy_index,
        );
        self.frame.status(
            &actors.player,
            true,
            actors.player.hp,
            actors.player_count,
            actors.player_index,
        );
    }

    fn animate(
        &mut self,
        battle: &Battle<'_>,
        mut actors: Actors,
        incoming_hp: &[u16],
    ) -> Result<bool, String> {
        for event in battle.events() {
            let start = Instant::now();
            match event {
                BattleEvent::Attack {
                    attacker,
                    target_hp,
                    message,
                } => {
                    let on_player = *attacker == Side::Opponent;
                    let before = if on_player {
                        actors.player.hp
                    } else {
                        actors.enemy.hp
                    };
                    while start.elapsed() < Duration::from_millis(345) {
                        let elapsed = start.elapsed().as_millis() as i32;
                        let lunge = (18 - (elapsed - 83).abs() / 5).clamp(0, 18);
                        let mut effect = if on_player {
                            Effect {
                                enemy_shift: (-lunge, lunge / 3),
                                ..Effect::default()
                            }
                        } else {
                            Effect {
                                player_shift: (lunge, -lunge / 3),
                                ..Effect::default()
                            }
                        };
                        let impact_time = elapsed - 80;
                        if impact_time > 0 && before != *target_hp {
                            let hp = interpolate(before, *target_hp, impact_time, 190);
                            let recoil = (7 - impact_time / 17).max(0);
                            let flash = impact_time < 125 && impact_time / 35 % 2 == 0;
                            if on_player {
                                actors.player.hp = hp;
                                effect.player_shift = (-recoil, 0);
                                effect.player_flash = flash;
                            } else {
                                actors.enemy.hp = hp;
                                effect.enemy_shift = (recoil, 0);
                                effect.enemy_flash = flash;
                            }
                            if impact_time < 155 {
                                effect.impact = Some((on_player, 6 + impact_time / 15));
                            }
                        }
                        if !self.animation_frame(&actors, effect, message)? {
                            return Ok(false);
                        }
                    }
                    if on_player {
                        actors.player.hp = *target_hp;
                    } else {
                        actors.enemy.hp = *target_hp;
                    }
                }
                BattleEvent::HpRestored { member, hp } => {
                    let name = &battle.party().members[*member].name;
                    let message = format!("{name} recovered HP.");
                    let before = actors.player.hp;
                    while start.elapsed() < Duration::from_millis(255) {
                        let mut effect = Effect::default();
                        if *member == actors.player_index {
                            actors.player.hp =
                                interpolate(before, *hp, start.elapsed().as_millis() as i32, 220);
                            effect.restore = Some(Side::Player);
                        }
                        if !self.animation_frame(&actors, effect, &message)? {
                            return Ok(false);
                        }
                    }
                    if *member == actors.player_index {
                        actors.player.hp = *hp;
                    }
                }
                BattleEvent::Switch { side, index } => {
                    let on_player = *side == Side::Player;
                    let name = if on_player {
                        actors.player = battle.party().members[*index].clone();
                        actors.player.hp = incoming_hp[*index];
                        actors.player_index = *index;
                        &actors.player.name
                    } else {
                        actors.enemy = battle.enemies()[*index].clone();
                        actors.enemy_index = *index;
                        &actors.enemy.name
                    };
                    let message = format!("{name} joins the battle.");
                    while start.elapsed() < Duration::from_millis(245) {
                        let shift = (34 - start.elapsed().as_millis() as i32 / 6).max(0);
                        let effect = if on_player {
                            Effect {
                                player_shift: (-shift, 0),
                                ..Effect::default()
                            }
                        } else {
                            Effect {
                                enemy_shift: (shift, 0),
                                ..Effect::default()
                            }
                        };
                        if !self.animation_frame(&actors, effect, &message)? {
                            return Ok(false);
                        }
                    }
                }
            }
        }
        Ok(true)
    }

    fn animation_frame(
        &mut self,
        actors: &Actors,
        effect: Effect,
        message: &str,
    ) -> Result<bool, String> {
        self.draw_arena(actors, effect);
        self.frame.log(message);
        self.frame.footer("BATTLE IN PROGRESS", "Q QUIT");
        let keys = self.present()?;
        Ok(!keys
            .iter()
            .any(|key| matches!(key, Key::Quit | Key::Closed)))
    }

    fn finish(&mut self, battle: &Battle<'_>, outcome: Outcome) -> Result<Outcome, String> {
        if outcome == Outcome::Quit {
            return Ok(outcome);
        }
        let message = match outcome {
            Outcome::Won if self.wild => format!("{} was knocked out.", battle.opponent().name),
            Outcome::Won => "You won the trainer battle!".into(),
            Outcome::Lost => "Your party was knocked out.".into(),
            Outcome::Captured => format!("{} joined your party!", battle.opponent().name),
            Outcome::Fled => "You got away safely.".into(),
            Outcome::Quit => unreachable!(),
        };
        loop {
            let mut actors = Actors::new(battle);
            let mut effect = Effect::default();
            if outcome == Outcome::Captured {
                actors.enemy.hp = 0;
                effect.impact = Some((false, 14));
            }
            self.draw_arena(&actors, effect);
            self.frame.log(&message);
            self.frame
                .option((109, 167, 102, 20), "CONTINUE", true, true);
            self.frame.footer("BATTLE COMPLETE", "ENTER TO CONTINUE");
            if self
                .present()?
                .into_iter()
                .any(|key| matches!(key, Key::Confirm | Key::Back | Key::Quit | Key::Closed))
            {
                return Ok(outcome);
            }
        }
    }

    fn present(&mut self) -> Result<Vec<Key>, String> {
        let start = Instant::now();
        let keys = self.window.present(&self.frame.pixels)?;
        std::thread::sleep(Duration::from_millis(16).saturating_sub(start.elapsed()));
        Ok(keys)
    }
}

struct Actors {
    player: Monster,
    enemy: Monster,
    player_index: usize,
    enemy_index: usize,
    player_count: usize,
    enemy_count: usize,
}

impl Actors {
    fn new(battle: &Battle<'_>) -> Self {
        Self {
            player: battle.player().clone(),
            enemy: battle.opponent().clone(),
            player_index: battle.active_index(),
            enemy_index: battle.opponent_index(),
            player_count: battle.party().members.len(),
            enemy_count: battle.enemies().len(),
        }
    }
}

#[derive(Default)]
struct Effect {
    player_shift: (i32, i32),
    enemy_shift: (i32, i32),
    player_flash: bool,
    enemy_flash: bool,
    impact: Option<(bool, i32)>,
    restore: Option<Side>,
}

fn interpolate(start: u16, end: u16, elapsed: i32, duration: i32) -> u16 {
    let (start, end) = (i32::from(start), i32::from(end));
    (start + (end - start) * elapsed.clamp(0, duration) / duration) as u16
}

#[derive(Clone, Copy, PartialEq)]
enum Target {
    Potion,
    Revive,
    Switch,
}

#[derive(Clone, Copy, PartialEq)]
enum Menu {
    Actions,
    Moves,
    Pack,
    Targets(Target),
}

#[derive(Clone, Copy)]
enum Choice {
    Menu(Menu),
    Action(BattleAction),
}

struct OptionEntry {
    label: String,
    choice: Choice,
    enabled: bool,
}

impl OptionEntry {
    fn new(label: impl Into<String>, choice: Choice, enabled: bool) -> Self {
        Self {
            label: label.into(),
            choice,
            enabled,
        }
    }
}

impl Menu {
    fn options(self, battle: &Battle<'_>) -> Vec<OptionEntry> {
        let party = battle.party();
        match self {
            Self::Actions => vec![
                OptionEntry::new("MOVES", Choice::Menu(Self::Moves), true),
                OptionEntry::new("PACK", Choice::Menu(Self::Pack), true),
                OptionEntry::new("PARTY", Choice::Menu(Self::Targets(Target::Switch)), true),
                OptionEntry::new("FLEE", Choice::Action(BattleAction::Flee), battle.is_wild()),
            ],
            Self::Moves => battle
                .player()
                .moves
                .iter()
                .enumerate()
                .map(|(index, mv)| {
                    let name: String = mv.name.chars().take(14).collect();
                    let label = format!("{} {name}", index + 1);
                    OptionEntry::new(label, Choice::Action(BattleAction::Move(index)), true)
                })
                .collect(),
            Self::Pack => {
                let mut options = vec![
                    OptionEntry::new(
                        format!("1 POTION ({})", party.potions),
                        Choice::Menu(Self::Targets(Target::Potion)),
                        party.potions > 0,
                    ),
                    OptionEntry::new(
                        format!("2 REVIVE ({})", party.revives),
                        Choice::Menu(Self::Targets(Target::Revive)),
                        party.revives > 0,
                    ),
                ];
                if battle.is_wild() {
                    options.push(OptionEntry::new(
                        format!("3 CAPTURE BALL ({})", party.balls),
                        Choice::Action(BattleAction::Capture),
                        party.balls > 0 && party.members.len() < PARTY_LIMIT,
                    ));
                }
                options
            }
            Self::Targets(target) => party
                .members
                .iter()
                .enumerate()
                .map(|(index, monster)| {
                    let name: String = monster.name.chars().take(13).collect();
                    let label = format!("{} {name}  {}HP", index + 1, monster.hp);
                    let (action, enabled) = match target {
                        Target::Potion => (
                            BattleAction::Potion(index),
                            party.potions > 0 && monster.hp > 0 && monster.hp < monster.max_hp(),
                        ),
                        Target::Revive => (
                            BattleAction::Revive(index),
                            party.revives > 0 && monster.hp == 0,
                        ),
                        Target::Switch => (
                            BattleAction::Switch(index),
                            index != battle.active_index() && monster.hp > 0,
                        ),
                    };
                    OptionEntry::new(label, Choice::Action(action), enabled)
                })
                .collect(),
        }
    }

    fn parent(self) -> Self {
        match self {
            Self::Targets(Target::Potion | Target::Revive) => Self::Pack,
            _ => Self::Actions,
        }
    }

    fn prompt(self) -> &'static str {
        match self {
            Self::Moves => "CHOOSE A MOVE",
            Self::Pack => "CHOOSE AN ITEM",
            Self::Targets(Target::Potion) => "POTION TARGET",
            Self::Targets(Target::Revive) => "REVIVE TARGET",
            Self::Targets(Target::Switch) => "SEND OUT A CREATURE",
            Self::Actions => "",
        }
    }

    fn bounds(self, index: usize) -> (i32, i32, i32, i32) {
        let index = index as i32;
        if self == Self::Actions {
            (8 + index * 77, 168, 73, 20)
        } else {
            (8 + (index % 2) * 154, 160 + (index / 2) * 12, 150, 11)
        }
    }

    fn navigate(self, index: usize, length: usize, key: Key) -> usize {
        if length == 0 {
            return 0;
        }
        match key {
            Key::Left => index.checked_sub(1).unwrap_or(length - 1),
            Key::Right => (index + 1) % length,
            Key::Up | Key::Down if self == Self::Actions => index,
            Key::Up => index.checked_sub(2).unwrap_or_else(|| {
                let last = length - 1;
                if last % 2 == index % 2 {
                    last
                } else {
                    last.saturating_sub(1)
                }
            }),
            Key::Down if index + 2 < length => index + 2,
            Key::Down => index % 2,
            _ => index,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_navigation_stays_within_short_and_partial_rows() {
        for menu in [Menu::Actions, Menu::Moves, Menu::Targets(Target::Potion)] {
            for length in 1..=6 {
                for index in 0..length {
                    for key in [Key::Up, Key::Down, Key::Left, Key::Right] {
                        assert!(menu.navigate(index, length, key) < length);
                    }
                }
            }
        }
    }

    #[test]
    fn hp_animation_ends_at_exact_damage_and_restore_values() {
        assert_eq!(interpolate(12, 1, -6, 190), 12);
        assert_eq!(interpolate(12, 1, 290, 190), 1);
        assert_eq!(interpolate(2, 12, 95, 190), 7);
    }
}
