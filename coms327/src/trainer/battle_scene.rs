use super::monster::Monster;
use super::sprites;

pub(super) const WIDTH: usize = 320;
pub(super) const HEIGHT: usize = 208;

const INK: u32 = 0x101923;
const SHADOW: u32 = 0x091119;
const LINE: u32 = 0x405263;
const PAPER: u32 = 0xf6e9ca;
const MUTED: u32 = 0x9bb4ba;
const GOLD: u32 = 0xffcb72;
const AQUA: u32 = 0x8cd9c2;

pub(super) struct Canvas {
    pub(super) pixels: Vec<u32>,
}

impl Canvas {
    pub(super) fn backdrop(wild: bool) -> Self {
        let mut out = Self {
            pixels: vec![INK; WIDTH * HEIGHT],
        };
        let sky = if wild {
            [0x242841, 0x343858, 0x494a69, 0x625b75, 0x866e7c]
        } else {
            [0x192f42, 0x234358, 0x30566a, 0x47697a, 0x687e85]
        };
        for (i, color) in sky.into_iter().enumerate() {
            out.rect(0, i as i32 * 13, 320, 13, color);
        }
        let glow = if wild { 0xffb785 } else { 0xbae5d3 };
        out.ellipse(260, 24, 16, 16, glow);
        out.rect(246, 29, 28, 3, sky[2]);
        out.rect(249, 35, 22, 2, sky[2]);
        for (x, y) in [
            (28, 22),
            (47, 13),
            (105, 25),
            (138, 15),
            (188, 30),
            (288, 19),
            (305, 10),
        ] {
            out.rect(x, y, 2, 2, 0xa996ad);
        }
        for (i, &(x, y, w, h)) in [
            (-18, 58, 92, 26),
            (57, 64, 74, 23),
            (133, 65, 85, 30),
            (215, 62, 65, 20),
            (276, 65, 55, 24),
        ]
        .iter()
        .enumerate()
        {
            out.ellipse(x, y, w, h, if i % 2 == 0 { 0x455467 } else { 0x495a69 });
        }
        out.rect(0, 67, 320, 57, 0x35474f);
        for x in (0..320).step_by(3) {
            let height = 4 + (x * 7 + x / 3 * 11) % 13;
            out.rect(x, 75 - height, 3, height, 0x35474f);
            out.rect(x, 84 - height / 2, 3, height / 2, 0x3e5458);
        }
        out.rect(0, 84, 320, 39, 0x3e5458);
        out.rect(0, 97, 320, 26, 0x455d5b);
        out.rect(0, 111, 320, 12, 0x48655f);
        for i in 0..93 {
            let x = (i * 47 + i / 3 * 53) % 320;
            let y = 79 + (i * 17 + i / 4 * 7) % 44;
            out.rect(
                x,
                y,
                2 + i % 5,
                1,
                if i % 3 == 0 { 0x61786b } else { 0x354e52 },
            );
        }
        out.platform(230, 76, 48, 10, wild);
        out.platform(80, 106, 63, 13, wild);
        out.rect(0, 123, 320, 85, INK);
        out.rect(0, 123, 320, 1, 0xabc0a4);
        out.rect(0, 124, 320, 2, SHADOW);
        out
    }

    fn platform(&mut self, x: i32, y: i32, width: i32, height: i32, wild: bool) {
        let (surface, rim, trail) = if wild {
            (0x8f9677, 0x76816b, 0xafb190)
        } else {
            (0x879198, 0x657881, 0xaab6b6)
        };
        self.ellipse(x, y + 4, width + 3, height, 0x314b4d);
        self.ellipse(x, y + 2, width, height, rim);
        self.ellipse(x, y, width - 2, height - 2, surface);
        self.ellipse(x, y - 1, width - 11, height - 4, trail);
        self.ellipse(x, y + 1, width - 14, height - 5, surface);
        for (dx, dy) in [(0, 5), (-17, -3), (19, 2), (-29, 3), (27, -2)] {
            self.rect(x + dx, y + dy, 4, 1, rim);
        }
    }

    pub(super) fn sprite(
        &mut self,
        monster: &Monster,
        player: bool,
        shift: (i32, i32),
        flash: bool,
    ) {
        let sprite = sprites::creature(&monster.name);
        let (center, bottom, scale) = if player { (80, 105, 2) } else { (230, 75, 2) };
        self.ellipse(center, bottom + 2, sprite.width.min(27) + 1, 4, 0x59665f);
        let (start_x, start_y) = (
            center - sprite.width * scale / 2 + shift.0,
            bottom - sprite.height * scale + shift.1,
        );
        for (x, y, mut color) in sprite.pixels() {
            let x = if player { sprite.width - 1 - x } else { x };
            if flash {
                color = 0xffead3;
            }
            self.rect(
                start_x + x * scale,
                start_y + y * scale,
                scale,
                scale,
                color,
            );
        }
        if monster.shiny {
            self.sparkle(start_x + sprite.width * scale, start_y + 8, GOLD);
        }
    }

    pub(super) fn impact(&mut self, on_player: bool, spread: i32) {
        let (x, y) = if on_player { (104, 80) } else { (207, 51) };
        for (dx, dy) in [(-1, 0), (1, -1), (0, 1), (-1, -1)] {
            self.sparkle(x + dx * spread, y + dy * spread, GOLD);
        }
        self.sparkle(x, y, PAPER);
    }

    pub(super) fn sparkle(&mut self, x: i32, y: i32, color: u32) {
        self.rect(x - 4, y, 9, 1, color);
        self.rect(x, y - 4, 1, 9, color);
        self.rect(x - 1, y - 1, 3, 3, color);
    }

    pub(super) fn heading(&mut self, wild: bool) {
        let title = if wild {
            "WILD ENCOUNTER"
        } else {
            "TRAINER BATTLE"
        };
        self.rect(11, 7, 90, 11, 0x293545);
        self.rect(11, 7, 2, 11, if wild { GOLD } else { AQUA });
        self.text(17, 9, title, PAPER);
    }

    pub(super) fn status(
        &mut self,
        monster: &Monster,
        player: bool,
        hp: u16,
        count: usize,
        active: usize,
    ) {
        let (x, y) = if player { (185, 89) } else { (12, 23) };
        let accent = if player { AQUA } else { GOLD };
        self.panel(x, y, 123, 30, 0x253846);
        self.rect(x + 1, y + 3, 2, 24, accent);
        self.text_clipped(x + 8, y + 5, &monster.name, PAPER, 13);
        self.text(x + 94, y + 5, &format!("L{}", monster.level), accent);
        self.text(x + 8, y + 16, "HP", MUTED);
        self.rect(x + 25, y + 16, 54, 6, SHADOW);
        let full = u32::from(monster.max_hp()).max(1);
        let filled = (u32::from(hp) * 52).div_ceil(full).min(52) as i32;
        if filled != 0 {
            let health = match filled {
                1..=12 => 0xf38a79,
                13..=26 => GOLD,
                _ => AQUA,
            };
            self.rect(x + 26, y + 17, filled, 4, health);
        }
        self.text(x + 80, y + 16, &format!("{hp}/{full}"), PAPER);
        for slot in 0..count.min(6) {
            self.rect(
                x + 25 + slot as i32 * 5,
                y + 25,
                3,
                1,
                if slot == active { accent } else { LINE },
            );
        }
    }

    pub(super) fn log(&mut self, message: &str) {
        self.panel(8, 129, 304, 29, 0x1f303d);
        let mut rows = message.lines().flat_map(|line| wrap(line, 47));
        for row in 0..2 {
            if let Some(line) = rows.next() {
                self.text(
                    18,
                    135 + row * 10,
                    &line,
                    if row == 0 { PAPER } else { MUTED },
                );
            }
        }
    }

    pub(super) fn option(
        &mut self,
        rect: (i32, i32, i32, i32),
        label: &str,
        selected: bool,
        enabled: bool,
    ) {
        let (x, y, w, h) = rect;
        let color = if selected { GOLD } else { LINE };
        self.rect(x, y, w, h, color);
        self.rect(
            x + 1,
            y + 1,
            w - 2,
            h - 2,
            if selected { 0x4f4437 } else { 0x253846 },
        );
        let foreground = if !enabled {
            MUTED
        } else if selected {
            GOLD
        } else {
            PAPER
        };
        if selected {
            let icon = y + (h - 5) / 2;
            self.rect(x + 4, icon, 1, 5, GOLD);
            self.rect(x + 5, icon + 1, 1, 3, GOLD);
            self.rect(x + 6, icon + 2, 1, 1, GOLD);
        }
        self.text_clipped(
            x + 11,
            y + (h - 7) / 2,
            label,
            foreground,
            ((w - 15) / 6) as usize,
        );
    }

    pub(super) fn footer(&mut self, left: &str, right: &str) {
        self.rect(8, 196, 304, 1, LINE);
        self.text(11, 200, left, MUTED);
        self.text(309 - right.chars().count() as i32 * 6, 200, right, MUTED);
    }

    fn panel(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32) {
        self.rect(x + 2, y + 3, w, h - 2, SHADOW);
        self.rect(x, y + 2, w, h - 4, LINE);
        self.rect(x + 2, y, w - 4, h, LINE);
        self.rect(x + 1, y + 2, w - 2, h - 4, color);
        self.rect(x + 2, y + 1, w - 4, h - 2, color);
    }

    fn text(&mut self, x: i32, y: i32, value: &str, color: u32) {
        self.text_clipped(x, y, value, color, usize::MAX);
    }

    fn text_clipped(&mut self, x: i32, y: i32, value: &str, color: u32, limit: usize) {
        for (index, ch) in value.chars().take(limit).enumerate() {
            for (row, bits) in glyph(ch).into_iter().enumerate() {
                for col in 0..5 {
                    if bits & (1 << (4 - col)) != 0 {
                        self.rect(x + index as i32 * 6 + col, y + row as i32, 1, 1, color);
                    }
                }
            }
        }
    }

    fn rect(&mut self, x: i32, y: i32, width: i32, height: i32, color: u32) {
        let left = x.clamp(0, WIDTH as i32) as usize;
        let right = (x + width).clamp(0, WIDTH as i32) as usize;
        for row in y.max(0)..(y + height).min(HEIGHT as i32) {
            let start = row as usize * WIDTH;
            self.pixels[start + left..start + right].fill(color);
        }
    }

    fn ellipse(&mut self, x: i32, y: i32, rx: i32, ry: i32, color: u32) {
        for dy in -ry..=ry {
            let vertical = dy * dy * rx * rx;
            let radius = (((rx * rx * ry * ry - vertical) as f32).sqrt() / ry as f32) as i32;
            self.rect(x - radius, y + dy, radius * 2 + 1, 1, color);
        }
    }
}

fn wrap(line: &str, columns: usize) -> Vec<String> {
    let mut rows = Vec::new();
    let mut row = String::new();
    let mut width = 0;
    for word in line.split_whitespace() {
        let length = word.chars().count();
        if width > 0 && width + 1 + length > columns {
            rows.push(std::mem::take(&mut row));
            width = 0;
        }
        if width > 0 {
            row.push(' ');
            width += 1;
        }
        row.extend(word.chars().take(columns));
        width += length.min(columns);
    }
    if width > 0 {
        rows.push(row);
    }
    rows
}

fn glyph(ch: char) -> [u8; 7] {
    match ch.to_ascii_uppercase() {
        'A' => [14, 17, 17, 31, 17, 17, 17],
        'B' => [30, 17, 17, 30, 17, 17, 30],
        'C' => [14, 17, 16, 16, 16, 17, 14],
        'D' => [30, 17, 17, 17, 17, 17, 30],
        'E' => [31, 16, 16, 30, 16, 16, 31],
        'F' => [31, 16, 16, 30, 16, 16, 16],
        'G' => [14, 17, 16, 23, 17, 17, 15],
        'H' => [17, 17, 17, 31, 17, 17, 17],
        'I' => [14, 4, 4, 4, 4, 4, 14],
        'J' => [7, 2, 2, 2, 2, 18, 12],
        'K' => [17, 18, 20, 24, 20, 18, 17],
        'L' => [16, 16, 16, 16, 16, 16, 31],
        'M' => [17, 27, 21, 21, 17, 17, 17],
        'N' => [17, 25, 21, 19, 17, 17, 17],
        'O' => [14, 17, 17, 17, 17, 17, 14],
        'P' => [30, 17, 17, 30, 16, 16, 16],
        'Q' => [14, 17, 17, 17, 21, 18, 13],
        'R' => [30, 17, 17, 30, 20, 18, 17],
        'S' => [15, 16, 16, 14, 1, 1, 30],
        'T' => [31, 4, 4, 4, 4, 4, 4],
        'U' => [17, 17, 17, 17, 17, 17, 14],
        'V' => [17, 17, 17, 17, 17, 10, 4],
        'W' => [17, 17, 17, 21, 21, 21, 10],
        'X' => [17, 17, 10, 4, 10, 17, 17],
        'Y' => [17, 17, 10, 4, 4, 4, 4],
        'Z' => [31, 1, 2, 4, 8, 16, 31],
        '0' => [14, 17, 19, 21, 25, 17, 14],
        '1' => [4, 12, 4, 4, 4, 4, 14],
        '2' => [14, 17, 1, 2, 4, 8, 31],
        '3' => [30, 1, 1, 14, 1, 1, 30],
        '4' => [2, 6, 10, 18, 31, 2, 2],
        '5' => [31, 16, 16, 30, 1, 1, 30],
        '6' => [14, 16, 16, 30, 17, 17, 14],
        '7' => [31, 1, 2, 4, 8, 8, 8],
        '8' => [14, 17, 17, 14, 17, 17, 14],
        '9' => [14, 17, 17, 15, 1, 1, 14],
        '.' => [0, 0, 0, 0, 0, 12, 12],
        ',' => [0, 0, 0, 0, 12, 4, 8],
        ':' => [0, 12, 12, 0, 12, 12, 0],
        '-' => [0, 0, 0, 31, 0, 0, 0],
        '/' => [1, 1, 2, 4, 8, 16, 16],
        '!' => [4, 4, 4, 4, 4, 0, 4],
        '(' => [2, 4, 8, 8, 8, 4, 2],
        ')' => [8, 4, 2, 2, 2, 4, 8],
        '\'' => [4, 4, 8, 0, 0, 0, 0],
        ' ' => [0; 7],
        _ => [14, 17, 1, 2, 4, 0, 4],
    }
}
