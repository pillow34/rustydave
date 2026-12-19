# Changelog

All notable changes to Rusty Dave will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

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
