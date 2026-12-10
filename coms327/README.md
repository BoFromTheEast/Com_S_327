# COM S 327 in Rust

Run these commands from the `coms327/` directory. The package uses Rust 1.88 or newer and the standard library. Interactive play uses an ANSI terminal with `stty` on macOS or Linux.

| Assignment | Run |
| --- | --- |
| 1.00 · Sobel edge detection | `cargo run --bin assignment0 -- input.pgm [output.pgm]` |
| 1.01 · Terrain generation | `cargo run --bin terrain_generation -- --seed 42` |
| 1.02 · World navigation | `cargo run --bin terrain_generation -- --seed 42 --world` |
| 1.03 · Hiker and rival distance maps | `cargo run --bin terrain_generation -- --seed 42 --distances` |
| 1.04 · Trainer simulation | `cargo run --bin poke327 -- --simulate --numtrainers 10` |
| 1.05 · Local trainer game | `cargo run --bin poke327 -- --local` |
| 1.06 · Trainer game with world travel | `cargo run --bin poke327 -- --overworld-only` |
| 1.07 · CSV explorer | `cargo run --bin pokedex -- --data-dir /path/to/csv` |
| 1.08 · Starter selection and encounters | `cargo run --bin poke327 -- --encounters-only` |
| 1.09 · Trainer game with battles | `cargo run` |
| 2.0 · Hades maze game | `cargo run --bin hades` |

Add `--help` after `--` for a program's full usage. Run `cargo test` to check
the port. The original submissions, course handouts, reference solutions, and
notes are in their archive directories.

## Terrain and image tools

The Sobel program reads binary P5 grayscale images, detects edges, and writes
an 8-bit P5 image. The default output is `sobel.pgm`. To try an image from
the original submission:

```sh
tar -xOf myCodes/Oo_Bo_1.00.tar.gz assignment0/motorcycle.pgm > /tmp/coms327-motorcycle.pgm
cargo run --bin assignment0 -- /tmp/coms327-motorcycle.pgm /tmp/coms327-sobel.pgm
```

In world mode, use `n`, `s`, `e`, or `w` to visit adjacent maps and `f X Y`
to fly. Coordinates run from −200 through 200, with positive X east and
positive Y south. Use `--at X Y` to choose the initial map. Distance maps show
the last two digits of the travel cost and leave impassable cells blank. Seeds
are repeatable within the Rust port. Map layouts and turn tie-breaks can
differ from the C/C++ versions.

## Trainer game

Choose one of three starters, then move with the arrow keys, vi keys
(`ykuhlbjn`), or numeric keypad. Use `.` or `5` to wait, `t` to list nearby
trainers, `>` to use a mart or center, `B` to open the bag, `?` to see the
controls and map symbols, and `Q` to quit.
Walk straight through a gate to enter a neighboring map. Press `f` and enter
two coordinates to fly, or press `p` to teleport within the map.

Win battles by knocking out the opponent's party. In a wild encounter, you
can also use a capture ball or try to flee. The 1.08 mode shows encounter
details before battles are introduced. For a fixed-length simulation, add
`--seed 42 --turns 5` to the 1.04 command.

### Pixel battles

Start the trainer game normally. On macOS, battles open a separate pixel-art
window when a graphical display is available. Use the arrow keys and Enter to
select a command, Esc to go back, and Enter to return to the map when a
battle ends. You can also press `1` or `2` to use a move, `p` for a potion,
`r` for a revive, or `s` to switch creatures. In a wild battle, `b` throws
a capture ball and `f` tries to flee. `Q` quits the game during a battle.

To try a pixel battle right away, run `cargo run -- --seed 27 --numtrainers 0`,
choose starter `1`, and press `4` once to step into a wild encounter.
Append `--text-battles` to play battles in the terminal. The game also uses
text battles automatically on other platforms or when a graphical display is
unavailable. The macOS window builds with Apple's command line tools and
requires no additional Rust crates.

The game uses a small original sample roster by default when it cannot find
course data. To use the course database, provide `--data-dir DIR` or set
`POKE327_DATA`. Both programs also check
`~/.poke327/pokedex/pokedex/data/csv/` and
`/share/cs327/pokedex/pokedex/data/csv/`. The game reads
`pokemon_species.csv`, `pokemon.csv`, `pokemon_stats.csv`, `moves.csv`, and
`pokemon_moves.csv`. The CSV explorer reads these and the additional tables
listed by its help command. For example, to write level-up moves to stdout:

```sh
cargo run --bin pokedex -- --data-dir /path/to/csv levelup --output -
```

## Hades

Move with WASD or the arrow keys, collect 50 pellets, and avoid the three
ghosts. Each pellet scores once. The ghosts wander by default as in the
submission. Add `--chase` to have them find routes toward you with A*.
