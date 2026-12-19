# Rusty Dave

Rusty Dave is a terminal-based platformer game written in Rust, inspired by classic games like "Dangerous Dave". It features procedural level generation, simple physics, and retro terminal graphics.

![Rusty Dave gameplay (classic mode)](docs/gameplay.gif)

![Rusty Dave gameplay (ASCII mode)](docs/gameplay-ascii.gif)

## Installation

The easiest way: download a prebuilt binary for Linux, macOS or Windows from the [latest release](https://github.com/pillow34/rustydave/releases/latest), extract it, and run `./rustydave`.

To build from source you need a recent stable Rust toolchain (2024 edition):

```bash
git clone https://github.com/pillow34/rustydave.git
cd rustydave
cargo run              # classic graphics
cargo run -- --ascii   # ASCII graphics
cargo run -- 3         # start at level 3
cargo run -- --continue  # resume at highest unlocked level
cargo run -- --daily     # today's daily level
cargo run -- --seed 42   # play/share a specific seed
cargo run -- --endless   # endless mode past the campaign
```

Keep `config.toml` next to the binary if you want to customise physics, keybindings or accessibility options. With Rust installed you can also `cargo install --git https://github.com/pillow34/rustydave`.

Every generated level is checked by a physics-based validator before you play it, so campaign, daily, seed and endless levels are always provably solvable.

## Gameplay

In Rusty Dave, you control Dave through a series of levels. Your objective in each level is:
1. Find and collect the **Trophy**.
2. Reach the **Exit** once you have the trophy.
3. Collect **Diamonds** along the way for extra points!

Be careful! If you touch a **Hazard**, you'll lose a life. You start with 3 lives. If you lose all lives, it's Game Over!

### Graphics Modes

The game supports two graphics modes:

1.  **Older Graphics (Default):** Uses single-character tiles for a classic retro feel.
2.  **ASCII Graphics:** Uses 2-character wide tiles for a more detailed "graphical" look (enable with `--ascii`).

#### Legend

| Element | Older Graphics | ASCII Graphics |
| :--- | :---: | :---: |
| Dave | `D` | `☺ ` |
| Wall | `#` | `██` |
| Trophy | `*` | `★ ` |
| Exit | `E` | `][` |
| Hazard | `^` | `▲▲` |
| Diamond | `+` | `♦ ` |

## Controls

- **Move Left:** `Left Arrow` or `A`
- **Move Right:** `Right Arrow` or `D`
- **Jump:** `Up Arrow`, `W`, or `Space`
- **Quit Game:** `Esc` or `Q`
- **Restart / Next Level:** `Enter` (when dead or level complete)

## Features

- **Procedural Levels:** Levels are generated on-the-fly, ensuring a unique experience while remaining solvable. Now supports multiple archetypes (Zig-zag and Islands).
- **Physics-based Movement:** Dave's movement includes acceleration, friction, and gravity for a smooth platforming feel.
- **Terminal Graphics:** Uses `crossterm` for cross-platform terminal manipulation and colors.
- **Progressive Difficulty:** 10 distinct levels to challenge your skills.
- **Lives & Score System:** Collect diamonds for points and manage your limited lives.
- **External Configuration:** Customize physics and keybindings via `config.toml`. You can change gravity, speed, jump height, and rebind keys without recompiling.
- **Reachability Validation:** Includes a sophisticated level validator that uses pathfinding to ensure every generated level is solvable.

## Configuration (config.toml)

You can customize the game by editing `config.toml` in the directory you launch the game from. If the file is missing, the game uses default values. Partial configs are fine — omitted fields keep their defaults — and invalid values are reported with an error instead of being silently ignored.

```toml
max_level = 10

[physics]
target_vx = 30.0
accel_ground = 200.0
accel_air = 80.0
jump_vy = -28.0
gravity = 80.0
coyote_time = 0.1
jump_buffer_time = 0.1
jump_release_gravity_mult = 3.0
friction = 400.0

[keys]
left = ["Left", "a", "A"]
right = ["Right", "d", "D"]
jump = ["Up", "w", "W", "Space"]
quit = ["Esc", "q", "Q"]
restart = ["Enter"]
```

## Level Design Example

Here is an example of a procedurally generated level (Level 1) using ASCII Graphics (`--ascii`):

```text
████████████████████████████████████████████████████████████████████████████████████████████████████████████████████████
██                                                                                                                    ██
██                                                                                                                    ██
██                                                                  ▲▲▲▲        ▲▲      ▲▲        ▲▲  ★               ██
██                                                  ████████████████████████████████████████████████████████████████████
██                                                                                                                    ██
██                                                                                                                    ██
██              ▲▲▲▲              ▲▲▲▲                                                                                ██
████████████████████████████████████████████████████████████                ██                                        ██
██                                                                                                                    ██
██                                                                                                                    ██
██                                                                              ▲▲      ▲▲▲▲              ▲▲          ██
██                                                  ████████████████████████████████████████████████████████████████████
██                                                                                                                    ██
██                                                                                                                    ██
██                                ▲▲▲▲        ▲▲                    ][                                                ██
██                            ████████████████████████████████████████████                                            ██
██  ☺                                                                                                                 ██
████████████████████                                                                                                  ██
██████████████████████████████████████▲▲████████████████████████████████████▲▲██████████████████████████████████████████
```

## Getting Started

### Prerequisites

- [Rust](https://www.rust-lang.org/tools/install) (latest stable version recommended)

### Running the Game

Clone the repository and run using Cargo:

```bash
# Runs with Older Graphics (Default)
cargo run

# Runs with ASCII Graphics
cargo run -- --ascii
```

You can also start at a specific level (up to the `max_level` defined in `config.toml`) and optionally specify the graphics mode:

```bash
# Start at Level 3 with Older Graphics
cargo run -- 3

# Start at Level 3 with ASCII Graphics
cargo run -- 3 --ascii
```

### Level Validation

To verify the solvability of all levels defined by `max_level` in your configuration, run:

```bash
cargo run --bin validate_levels
```

This tool uses Breadth-First Search (BFS) to simulate player movement and ensure the Trophy and Exit are reachable in every level.

## Technical Details

- **Language:** Rust 2024 edition.
- **Library:** `crossterm` for terminal handling (raw mode, colors, cursor movement).
- **Architecture:** 
    - `src/main.rs`: Game loop, physics update, and rendering logic.
    - `src/lib.rs`: Tile definitions, level generation, and a simple custom RNG.

## License

This project is open-source. Feel free to explore and modify!

## Contributing

Contributions are welcome! See [CONTRIBUTING.md](CONTRIBUTING.md) for setup, testing and pull request guidelines, and check the [issues](https://github.com/pillow34/rustydave/issues) and [milestones](https://github.com/pillow34/rustydave/milestones) for the roadmap.

## License

Rusty Dave is open source under the [MIT License](LICENSE).
