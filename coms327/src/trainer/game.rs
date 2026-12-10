use super::monster::{attack, exchange, level_at, Database, Monster};
use super::{Action, World};
use crate::terminal::{Key, Terminal};
use crate::terrain::{Direction, Tile, WorldPos};
use crate::Rng;
use std::fmt::Write;
use std::io;

const PARTY_LIMIT: usize = 6;
const SUPPLIES: u8 = 5;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Local,
    Overworld,
    Encounters,
    Battles,
}

impl Mode {
    pub fn has_monsters(self) -> bool {
        matches!(self, Self::Encounters | Self::Battles)
    }
}

#[derive(Clone, Copy)]
enum Item {
    Potion,
    Revive,
}

struct Party {
    members: Vec<Monster>,
    balls: u8,
    potions: u8,
    revives: u8,
}

impl Party {
    fn new(members: Vec<Monster>) -> Self {
        Self {
            members,
            balls: SUPPLIES,
            potions: SUPPLIES,
            revives: SUPPLIES,
        }
    }

    fn summary(&self) -> String {
        format!(
            "Capture balls {}   Potions {}   Revives {}\n{}",
            self.balls,
            self.potions,
            self.revives,
            roster(&self.members)
        )
    }

    fn use_item(&mut self, item: Item, member: usize) -> Option<String> {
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

    fn restock(&mut self) {
        self.balls = SUPPLIES;
        self.potions = SUPPLIES;
        self.revives = SUPPLIES;
    }

    fn heal(&mut self) {
        for member in &mut self.members {
            member.hp = member.max_hp();
        }
    }
}

enum Outcome {
    Won,
    Lost,
    Captured,
    Fled,
    Quit,
}

pub fn play(
    seed: u64,
    trainers: Option<usize>,
    mode: Mode,
    db: Option<&Database>,
) -> io::Result<()> {
    let terminal = Terminal::new(false)?;
    let mut rng = Rng::new(seed ^ 0xf00a_1ac8);
    let mut world = World::new(seed, trainers, db);
    let mut party = Party::new(match db {
        Some(db) => match choose_starter(&terminal, db, &mut rng)? {
            Some(starter) => vec![starter],
            None => return Ok(()),
        },
        None => Vec::new(),
    });
    let mut message = format!("Seed {seed}");
    'game: loop {
        let mut frame = world.frame(terminal.interactive());
        writeln!(frame, "{message}").unwrap();
        frame.push_str("Arrows move   . wait   t trainers   > enter");
        if mode.has_monsters() {
            frame.push_str("   B bag");
        }
        frame.push_str("   ? help   Q quit\n");
        terminal.show(&frame)?;
        message.clear();
        let key = terminal.key()?;
        if matches!(key, Key::Char('Q') | Key::Eof) {
            break;
        }
        let mut moved = false;
        if let Some(direction) = direction(key) {
            match world.walk(direction, db, mode != Mode::Local) {
                Action::Moved => moved = true,
                Action::Blocked => {
                    message = "That way is blocked.".into();
                    continue;
                }
                Action::Trainer(index) => {
                    match encounter_trainer(
                        &terminal, &mut world, &mut party, index, mode, &mut rng,
                    )? {
                        Some(status) => message = status,
                        None => break,
                    }
                }
            }
        } else {
            match key {
                Key::Char('5' | ' ' | '.') => {}
                Key::Char('>' | '<') => {
                    message = match world.area().map.tile(world.player) {
                        Tile::Mart => {
                            party.restock();
                            "The mart replenished your supplies.".into()
                        }
                        Tile::Center => {
                            party.heal();
                            "The center restored your party to full health.".into()
                        }
                        _ => {
                            message = "Stand on M or C to use a building.".into();
                            continue;
                        }
                    };
                }
                Key::Char('t') => {
                    if !show_trainers(&terminal, &world)? {
                        break;
                    }
                    continue;
                }
                Key::Char('B') if db.is_some() => {
                    if !show_bag(&terminal, &mut party)? {
                        break;
                    }
                    continue;
                }
                Key::Char('p') if mode != Mode::Local => {
                    world.player = world.area_mut().teleport();
                    moved = true;
                }
                Key::Char('f') if mode != Mode::Local => {
                    let Some(line) =
                        terminal.line("Fly to X Y (each from -200 to 200, Esc cancels): ")?
                    else {
                        if !terminal.interactive() {
                            break;
                        }
                        continue;
                    };
                    let mut coordinates = line.split_whitespace();
                    if let (Some(x), Some(y), None) =
                        (coordinates.next(), coordinates.next(), coordinates.next())
                    {
                        if let Some(position) = WorldPos::parse(x, y) {
                            world.visit(position, db);
                            world.player = world.area_mut().teleport();
                            moved = true;
                        }
                    }
                    if !moved {
                        message = "Enter two coordinates from -200 to 200.".into();
                        continue;
                    }
                }
                Key::Char('?') => {
                    if !show_help(&terminal, mode)? {
                        break;
                    }
                    continue;
                }
                Key::Char('q') => {
                    message = "Use uppercase Q to quit.".into();
                    continue;
                }
                _ => continue,
            }
        }
        if moved && world.area().map.tile(world.player) == Tile::TallGrass && rng.chance(10) {
            if let Some(db) = db {
                let level = level_at(world.position, &mut rng);
                let mut wild = [db.generate(&mut rng, level)];
                if mode == Mode::Encounters {
                    if !inspect_monsters(&terminal, "Wild encounter", &wild)? {
                        break;
                    }
                } else {
                    match battle(&terminal, &mut party, &mut wild, true, &mut rng)? {
                        Outcome::Won => {
                            message = format!("The wild {} was knocked out.", wild[0].name)
                        }
                        Outcome::Fled => message = "You fled the encounter.".into(),
                        Outcome::Captured => {
                            message = format!("You captured {}.", wild[0].name);
                            party.members.push(wild[0].clone());
                        }
                        Outcome::Lost => message = "Your party was knocked out.".into(),
                        Outcome::Quit => break,
                    }
                }
            }
        }
        if db.is_some() && party.members.iter().all(|member| member.hp == 0) {
            terminal.show("Your party was knocked out. Game over.\n")?;
            break;
        }
        let turn = world.advance();
        while let Some(index) = world.area_mut().advance(&turn, mode == Mode::Battles) {
            match encounter_trainer(&terminal, &mut world, &mut party, index, mode, &mut rng)? {
                Some(status) => message = status,
                None => break 'game,
            }
            if party.members.iter().all(|member| member.hp == 0) {
                terminal.show("Your party was knocked out. Game over.\n")?;
                break 'game;
            }
        }
    }
    Ok(())
}

pub fn simulate(seed: u64, trainers: usize, turns: Option<usize>) -> io::Result<()> {
    let terminal = Terminal::new(true)?;
    let mut world = World::new(seed, Some(trainers), None);
    let mut turn_number = 0;
    loop {
        terminal.show(&format!(
            "Seed {seed}   Turn {turn_number}\n{}",
            world.frame(terminal.interactive())
        ))?;
        if turns.is_some_and(|limit| turn_number >= limit) {
            break;
        }
        if turns.is_none() && matches!(terminal.key()?, Key::Char('q' | 'Q') | Key::Eof) {
            break;
        }
        let turn = world.advance();
        world.area_mut().advance(&turn, false);
        turn_number += 1;
    }
    Ok(())
}

fn direction(key: Key) -> Option<Direction> {
    Some(match key {
        Key::Char('7' | 'y') | Key::Home => (-1, -1),
        Key::Char('8' | 'k') | Key::Up => (0, -1),
        Key::Char('9' | 'u') | Key::PageUp => (1, -1),
        Key::Char('4' | 'h') | Key::Left => (-1, 0),
        Key::Char('6' | 'l') | Key::Right => (1, 0),
        Key::Char('1' | 'b') | Key::End => (-1, 1),
        Key::Char('2' | 'j') | Key::Down => (0, 1),
        Key::Char('3' | 'n') | Key::PageDown => (1, 1),
        _ => return None,
    })
}

fn show_help(terminal: &Terminal, mode: Mode) -> io::Result<bool> {
    let mut help = String::from(
        "Controls\n\
         Arrows / keypad / ykuhlbjn   Move\n\
         . / 5 / Space                Wait a turn\n\
         t                            List nearby trainers\n\
         >                            Use the building you're standing on\n",
    );
    if mode.has_monsters() {
        help.push_str("B                            Open your bag\n");
    }
    if mode != Mode::Local {
        help.push_str(
            "f                            Fly to X Y (-200 to 200)\n\
             p                            Teleport within this map\n",
        );
    }
    help.push_str(
        "\nMap symbols\n\
         @  You     #  Road     .  Clearing     :  Tall grass\n\
         C  Center  M  Mart     ~  Water        h r p w s e m  Trainers\n",
    );
    if mode != Mode::Local {
        help.push_str("Walk straight through a # at the edge to visit the next map.\n");
    }
    if mode.has_monsters() {
        help.push_str("The center heals your party. The mart refills your bag.\n");
        help.push_str("Walking through tall grass can trigger a wild encounter.\n");
    }
    if mode == Mode::Battles {
        help.push_str(
            "In battle, press a number to use a move. In the wild, b captures and f flees.\n",
        );
    }
    help.push_str("\nPress any key to return to the map. Q quits.\n");
    terminal.show(&help)?;
    Ok(!matches!(terminal.key()?, Key::Char('Q') | Key::Eof))
}

fn choose_starter(
    terminal: &Terminal,
    db: &Database,
    rng: &mut Rng,
) -> io::Result<Option<Monster>> {
    let options: [_; 3] = std::array::from_fn(|_| db.starter(rng));
    let mut screen = String::from("Choose a starter (1–3, Q to quit)\n");
    for (index, monster) in options.iter().enumerate() {
        writeln!(screen, "\n[{}] {}", index + 1, monster.describe()).unwrap();
    }
    terminal.show(&screen)?;
    loop {
        match terminal.key()? {
            Key::Eof | Key::Char('Q') => return Ok(None),
            key => {
                if let Some(index) = selection(key, options.len()) {
                    return Ok(Some(options[index].clone()));
                }
            }
        }
    }
}

fn encounter_trainer(
    terminal: &Terminal,
    world: &mut World,
    party: &mut Party,
    index: usize,
    mode: Mode,
    rng: &mut Rng,
) -> io::Result<Option<String>> {
    let trainer = &mut world.area_mut().trainers[index];
    let name = trainer.kind.name();
    if trainer.defeated {
        return Ok(Some(format!("{name} has already been defeated.")));
    }
    let status = match mode {
        Mode::Battles => {
            match battle(terminal, party, &mut trainer.party, false, rng)? {
                Outcome::Won => trainer.defeated = true,
                Outcome::Lost => return Ok(Some("Your party was knocked out.".into())),
                Outcome::Quit => return Ok(None),
                Outcome::Captured | Outcome::Fled => {
                    unreachable!("trainer battles cannot be escaped")
                }
            }
            format!("{name} was defeated.")
        }
        Mode::Encounters => {
            if !inspect_monsters(terminal, name, &trainer.party)? {
                return Ok(None);
            }
            format!("You met a {name}.")
        }
        Mode::Local | Mode::Overworld => {
            trainer.defeated = true;
            format!("You defeated the {name}.")
        }
    };
    Ok(Some(status))
}

fn battle(
    terminal: &Terminal,
    party: &mut Party,
    enemies: &mut [Monster],
    wild: bool,
    rng: &mut Rng,
) -> io::Result<Outcome> {
    let mut opponent = 0;
    let mut active = match party.members.iter().position(|member| member.hp > 0) {
        Some(index) => index,
        None => return Ok(Outcome::Lost),
    };
    let mut message = String::new();
    loop {
        if enemies[opponent].hp == 0 {
            opponent += 1;
            if opponent == enemies.len() {
                return Ok(Outcome::Won);
            }
        }
        if party.members[active].hp == 0 {
            match party.members.iter().position(|member| member.hp > 0) {
                Some(index) => {
                    active = index;
                    writeln!(message, "{} joins the battle.", party.members[index].name).unwrap();
                }
                None => return Ok(Outcome::Lost),
            }
        }
        let foe = &mut enemies[opponent];
        let mut screen = format!(
            "{}\n\nYour creature\n{}\n\n{}\n{}\n\n",
            if wild {
                "Wild encounter"
            } else {
                "Trainer battle"
            },
            party.members[active].describe(),
            if wild { "Wild creature" } else { "Opponent" },
            foe.describe()
        );
        for (index, mv) in party.members[active].moves.iter().enumerate() {
            writeln!(screen, "[{}] {}", index + 1, mv.name).unwrap();
        }
        writeln!(
            screen,
            "[p] Potion ({})   [r] Revive ({})   [s] Switch",
            party.potions, party.revives
        )
        .unwrap();
        if wild {
            writeln!(screen, "[b] Capture ball ({})   [f] Flee", party.balls).unwrap();
        }
        writeln!(screen, "{message}").unwrap();
        terminal.show(&screen)?;
        let key = terminal.key()?;
        if let Some(mv) = selection(key, party.members[active].moves.len()) {
            message = exchange(&mut party.members[active], foe, mv, rng);
            continue;
        }
        let action = match key {
            Key::Eof | Key::Char('Q') => return Ok(Outcome::Quit),
            Key::Char('b') if wild && party.balls > 0 && party.members.len() < PARTY_LIMIT => {
                party.balls -= 1;
                return Ok(Outcome::Captured);
            }
            Key::Char('b') if wild => {
                message = if party.balls == 0 {
                    "You have no capture balls."
                } else {
                    "Your party is full."
                }
                .into();
                continue;
            }
            Key::Char('f') if wild => {
                if rng.chance(95) {
                    return Ok(Outcome::Fled);
                }
                Some("You could not flee.".into())
            }
            Key::Char('p' | 'r' | 's') => {
                let (selected, exit) = choose_member(terminal, &party.members)?;
                if exit {
                    return Ok(Outcome::Quit);
                }
                let Some(index) = selected else { continue };
                match key {
                    Key::Char('p') => party.use_item(Item::Potion, index),
                    Key::Char('r') => party.use_item(Item::Revive, index),
                    _ if party.members[index].hp > 0 && index != active => {
                        active = index;
                        Some(format!("{} joins the battle.", party.members[index].name))
                    }
                    _ => None,
                }
            }
            _ => continue,
        };
        if let Some(action) = action {
            message = format!(
                "{action}\n{}",
                attack(foe, &mut party.members[active], 0, rng)
            );
        } else {
            message = "That choice cannot be used on this party member.".into();
        }
    }
}

fn choose_member(terminal: &Terminal, members: &[Monster]) -> io::Result<(Option<usize>, bool)> {
    terminal.show(&format!(
        "Choose a party member (c cancels)\n{}",
        roster(members)
    ))?;
    loop {
        let key = terminal.key()?;
        match key {
            Key::Eof | Key::Char('Q') => return Ok((None, true)),
            Key::Escape | Key::Char('c') => return Ok((None, false)),
            _ => {
                if let Some(index) = selection(key, members.len()) {
                    return Ok((Some(index), false));
                }
            }
        }
    }
}

fn selection(key: Key, length: usize) -> Option<usize> {
    let Key::Char(ch @ '1'..='9') = key else {
        return None;
    };
    let index = usize::from(ch as u8 - b'1');
    (index < length).then_some(index)
}

fn roster(members: &[Monster]) -> String {
    let mut output = String::new();
    for (index, member) in members.iter().enumerate() {
        writeln!(
            output,
            "[{}] {} Lv. {} HP {}/{}",
            index + 1,
            member.name,
            member.level,
            member.hp,
            member.max_hp()
        )
        .unwrap();
    }
    output
}

fn inspect_monsters(terminal: &Terminal, title: &str, members: &[Monster]) -> io::Result<bool> {
    let mut output = format!("{title}\n");
    for member in members {
        writeln!(output, "\n{}", member.describe()).unwrap();
    }
    output.push_str("\nPress any key to continue.\n");
    terminal.show(&output)?;
    Ok(!matches!(terminal.key()?, Key::Eof | Key::Char('Q')))
}

fn show_trainers(terminal: &Terminal, world: &World) -> io::Result<bool> {
    let roster = world.area().trainer_roster(world.player);
    let mut scroll = 0;
    loop {
        let mut output = format!("{} nearby trainers\n", roster.len());
        for trainer in roster.iter().skip(scroll).take(18) {
            writeln!(output, "{trainer}").unwrap();
        }
        output.push_str("Up/down scroll   Esc or t closes\n");
        terminal.show(&output)?;
        match terminal.key()? {
            Key::Eof | Key::Char('Q') => return Ok(false),
            Key::Escape | Key::Char('t' | 'q') => return Ok(true),
            Key::Up | Key::Char('k') => scroll = scroll.saturating_sub(1),
            Key::Down | Key::Char('j') if scroll + 18 < roster.len() => scroll += 1,
            _ => {}
        }
    }
}

fn show_bag(terminal: &Terminal, party: &mut Party) -> io::Result<bool> {
    let mut message = String::new();
    loop {
        terminal.show(&format!(
            "Bag\n{}\n[p] Potion   [r] Revive   [e] Exit\n{message}\n",
            party.summary()
        ))?;
        let item = match terminal.key()? {
            Key::Char('p') => Item::Potion,
            Key::Char('r') => Item::Revive,
            Key::Char('e' | 'B') | Key::Escape => return Ok(true),
            Key::Eof | Key::Char('Q') => return Ok(false),
            _ => continue,
        };
        let (selected, exit) = choose_member(terminal, &party.members)?;
        if exit {
            return Ok(false);
        }
        if let Some(index) = selected {
            message = party
                .use_item(item, index)
                .unwrap_or_else(|| "That item cannot be used on this party member.".into());
        }
    }
}
