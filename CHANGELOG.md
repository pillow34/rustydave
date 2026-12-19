# Changelog

All notable changes to Rusty Dave will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [1.0.0] - 2026-12-19

### Fixed
- Rare seeds (found by a 500-seed validator sweep) could generate levels the physics validator could not prove solvable; the game now deterministically falls back to a provably solvable seed, so daily/seed/endless modes never serve an impossible level.

### Changed
- README install section leads with prebuilt binaries; docs pass for launch.
- v1.0: campaign, seed/daily/endless modes, save data, themes and accessibility options are stable.

## [0.6.0] - 2026-12-19

### Added
- Graphics polish: diff renderer (no flicker), truecolor with 16-colour fallback.
- Five per-level themes (Cave, Forest, Lava, Ice, Night), block tile art with highlighted platform tops, parallax star/silhouette background.
- Animated Dave: facing, run cycle, jump/fall poses, blink, death pose.
- Particles, level-start wipe transition, optional screen shake; ASCII-art title logo.
- Gameplay GIFs in the README.

## [0.5.0] - 2026-12-19

### Added
- MIT licence, contributor documentation, issue/PR templates and CI on Linux/macOS/Windows.
- Title, pause, game-over and victory screens; HUD with lives, timer and best time.
- Persistent save data: high score, unlocked level, best times; `--continue`.
- Seed sharing (`--seed`), daily level (`--daily`) and endless mode (`--endless`).
- Physics-based level validator proving generated levels are solvable; property tests.
- Guaranteed collectibles and a difficulty curve across the campaign.
- Accessibility options: `--no-color`, `--no-animations`, optional bell sounds (`--sound`).
- `--help`/`--version` and clear errors for unknown arguments.

### Fixed
- Sticky keys on terminals without key-release events; Ctrl+C quits.
- Partial/invalid `config.toml` handling (no more silent ignore or `max_level = 0` panic).
- Terminal restoration on exit/error, resize handling, minimum-size message.
- Physics tunnelling through platforms and hazards at high fall speed.

## [0.1.1] - 2026-01-29

### Added
- Terminal platformer gameplay: procedural levels (Zig-zag and Floating Islands), trophy/exit objective, diamonds, hazards, lives and score.
- Two graphics modes: classic single-character tiles and ASCII tiles (`--ascii`).
- Configurable physics and keybindings via `config.toml`.
- Level validator and level printer binaries.
