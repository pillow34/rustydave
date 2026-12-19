//! Shared library for Rusty Dave game logic.
//! Contains level generation, tile definitions, and random number generation.

// Grid coordinates are clearer as index loops in this codebase.
#![allow(clippy::needless_range_loop)]

use crossterm::event::KeyCode;
use serde::{Deserialize, Serialize};
use std::fs;

/// Width of the game level in tiles.
pub const LEVEL_WIDTH: usize = 60;
/// Height of the game level in tiles.
pub const LEVEL_HEIGHT: usize = 20;

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct PhysicsConfig {
    /// Target horizontal velocity in units/second.
    pub target_vx: f32,
    /// Acceleration on solid ground.
    pub accel_ground: f32,
    /// Acceleration while in the air.
    pub accel_air: f32,
    /// Initial upward velocity for a jump (negative value).
    pub jump_vy: f32,
    /// Downward gravity acceleration.
    pub gravity: f32,
    /// Time window (in seconds) after leaving a platform where Dave can still jump.
    pub coyote_time: f32,
    /// Time window (in seconds) to buffer a jump input before landing.
    pub jump_buffer_time: f32,
    /// Gravity multiplier applied when the jump button is released early.
    pub jump_release_gravity_mult: f32,
    /// Friction applied when no horizontal input is given.
    pub friction: f32,
    /// Maximum downward velocity (terminal velocity).
    pub max_fall_speed: f32,
}

/// Accessibility and presentation options.
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct AccessibilityConfig {
    /// Use ANSI colours. Disable for monochrome terminals.
    pub color: bool,
    /// Animate collectibles/Dave. Disable to reduce flashing/motion.
    pub animations: bool,
    /// Play terminal-bell sounds on events. Off by default.
    pub sound: bool,
}

impl Default for AccessibilityConfig {
    fn default() -> Self {
        AccessibilityConfig {
            color: true,
            animations: true,
            sound: false,
        }
    }
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct KeysConfig {
    /// Keys mapped to moving left.
    pub left: Vec<String>,
    /// Keys mapped to moving right.
    pub right: Vec<String>,
    /// Keys mapped to jumping.
    pub jump: Vec<String>,
    /// Keys mapped to quitting the game.
    pub quit: Vec<String>,
    /// Keys mapped to restarting or continuing to the next level.
    pub restart: Vec<String>,
    /// Keys mapped to pausing/resuming.
    pub pause: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Config {
    /// Maximum level Dave can reach.
    #[serde(default = "default_max_level")]
    pub max_level: u32,
    /// Physics-related constants.
    #[serde(default)]
    pub physics: PhysicsConfig,
    /// Keyboard mapping configuration.
    #[serde(default)]
    pub keys: KeysConfig,
    /// Accessibility and presentation options.
    #[serde(default)]
    pub accessibility: AccessibilityConfig,
}

fn default_max_level() -> u32 {
    10
}

impl Default for PhysicsConfig {
    fn default() -> Self {
        PhysicsConfig {
            target_vx: 30.0,
            accel_ground: 200.0,
            accel_air: 80.0,
            jump_vy: -28.0,
            gravity: 80.0,
            coyote_time: 0.1,
            jump_buffer_time: 0.1,
            jump_release_gravity_mult: 3.0,
            friction: 400.0,
            max_fall_speed: 50.0,
        }
    }
}

impl Default for KeysConfig {
    fn default() -> Self {
        KeysConfig {
            left: vec!["Left".to_string(), "a".to_string(), "A".to_string()],
            right: vec!["Right".to_string(), "d".to_string(), "D".to_string()],
            jump: vec![
                "Up".to_string(),
                "w".to_string(),
                "W".to_string(),
                "Space".to_string(),
            ],
            quit: vec!["Esc".to_string(), "q".to_string(), "Q".to_string()],
            restart: vec!["Enter".to_string()],
            pause: vec!["p".to_string(), "P".to_string()],
        }
    }
}

impl Default for Config {
    fn default() -> Self {
        Config {
            max_level: default_max_level(),
            physics: PhysicsConfig::default(),
            keys: KeysConfig::default(),
            accessibility: AccessibilityConfig::default(),
        }
    }
}

impl Config {
    /// Parses and validates configuration from a TOML string.
    /// Missing fields fall back to defaults, so partial configs work.
    pub fn from_toml_str(content: &str) -> Result<Self, String> {
        let config: Config =
            toml::from_str(content).map_err(|e| format!("invalid config.toml: {e}"))?;
        config.validate()?;
        Ok(config)
    }

    /// Loads `config.toml` from the current directory.
    /// A missing file yields defaults; a present but invalid file is an
    /// error, so typos are reported instead of silently ignored.
    pub fn load() -> Result<Self, String> {
        match fs::read_to_string("config.toml") {
            Ok(content) => Config::from_toml_str(&content),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Config::default()),
            Err(e) => Err(format!("could not read config.toml: {e}")),
        }
    }

    /// Checks that configuration values are usable by the game.
    pub fn validate(&self) -> Result<(), String> {
        if self.max_level == 0 {
            return Err("max_level must be at least 1".to_string());
        }
        let p = &self.physics;
        let checks: [(&str, bool); 10] = [
            ("physics.target_vx must be positive", p.target_vx > 0.0),
            (
                "physics.accel_ground must not be negative",
                p.accel_ground >= 0.0,
            ),
            ("physics.accel_air must not be negative", p.accel_air >= 0.0),
            ("physics.jump_vy must be negative", p.jump_vy < 0.0),
            ("physics.gravity must be positive", p.gravity > 0.0),
            (
                "physics.coyote_time must be between 0 and 1",
                (0.0..=1.0).contains(&p.coyote_time),
            ),
            (
                "physics.jump_buffer_time must be between 0 and 1",
                (0.0..=1.0).contains(&p.jump_buffer_time),
            ),
            (
                "physics.jump_release_gravity_mult must be at least 1",
                p.jump_release_gravity_mult >= 1.0,
            ),
            ("physics.friction must not be negative", p.friction >= 0.0),
            (
                "physics.max_fall_speed must be positive",
                p.max_fall_speed > 0.0,
            ),
        ];
        for (message, ok) in checks {
            if !ok {
                return Err(message.to_string());
            }
        }
        let key_lists: [(&str, &[String]); 6] = [
            ("keys.left", &self.keys.left),
            ("keys.right", &self.keys.right),
            ("keys.jump", &self.keys.jump),
            ("keys.quit", &self.keys.quit),
            ("keys.restart", &self.keys.restart),
            ("keys.pause", &self.keys.pause),
        ];
        for (name, list) in key_lists {
            if list.is_empty() {
                return Err(format!("{name} must bind at least one key"));
            }
            for key in list {
                let known = matches!(
                    key.as_str(),
                    "Left" | "Right" | "Up" | "Down" | "Enter" | "Esc" | "Space"
                ) || key.chars().count() == 1;
                if !known {
                    return Err(format!(
                        "unknown key '{key}' in {name} (use a single character or Left/Right/Up/Down/Enter/Esc/Space)"
                    ));
                }
            }
        }
        Ok(())
    }

    /// Checks if a given `KeyCode` matches any of the keys in the provided `key_list`.
    pub fn key_matches(&self, code: KeyCode, key_list: &[String]) -> bool {
        for k in key_list {
            let matches = match k.as_str() {
                "Left" => code == KeyCode::Left,
                "Right" => code == KeyCode::Right,
                "Up" => code == KeyCode::Up,
                "Down" => code == KeyCode::Down,
                "Enter" => code == KeyCode::Enter,
                "Esc" => code == KeyCode::Esc,
                "Space" => code == KeyCode::Char(' '),
                s if s.chars().count() == 1 => {
                    let c = s.chars().next().unwrap();
                    code == KeyCode::Char(c)
                        || code == KeyCode::Char(c.to_lowercase().next().unwrap())
                        || code == KeyCode::Char(c.to_uppercase().next().unwrap())
                }
                _ => false,
            };
            if matches {
                return true;
            }
        }
        false
    }
}

/// Represents the different types of tiles in the game.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tile {
    /// Empty space that Dave can move through.
    Empty,
    /// Solid wall that Dave cannot move through.
    Wall,
    /// The trophy that Dave must collect to exit.
    Trophy,
    /// The exit door that Dave must reach after collecting the trophy.
    Exit,
    /// Deadly hazards (like fire or spikes) that kill Dave on contact.
    Hazard,
    /// Collectible diamonds that grant 100 points each.
    Diamond,
}

/// A simple, deterministic random number generator for level generation.
pub struct SimpleRng {
    state: u64,
}

impl SimpleRng {
    /// Creates a new `SimpleRng` with the given seed.
    pub fn new(seed: u32) -> Self {
        let mut state = seed as u64 + 0x9E3779B97F4A7C15;
        // Basic mixing
        state = (state ^ (state >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        state = (state ^ (state >> 27)).wrapping_mul(0x94D049BB133111EB);
        state = state ^ (state >> 31);
        SimpleRng { state }
    }

    /// Generates the next random 32-bit unsigned integer.
    pub fn next_u32(&mut self) -> u32 {
        self.state = self.state.wrapping_mul(6364136223846793005).wrapping_add(1);
        (self.state >> 32) as u32
    }

    /// Generates a random 32-bit unsigned integer in the range [min, max).
    pub fn range(&mut self, min: u32, max: u32) -> u32 {
        if min >= max {
            return min;
        }
        min + (self.next_u32() % (max - min))
    }
}

/// Difficulty parameters for a level: hazards get denser and more
/// diamonds are on offer as levels progress, capped so late levels
/// stay fair. Levels beyond the campaign use the cap.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Difficulty {
    /// Percent chance per eligible floor column of a floor hazard.
    pub floor_hazard_chance: u32,
    /// Percent chance per eligible platform column of a platform hazard.
    pub platform_hazard_chance: u32,
    /// Number of diamonds the generator guarantees to place.
    pub diamond_target: usize,
}

pub fn difficulty_for_level(level_num: u32) -> Difficulty {
    let step = level_num.saturating_sub(1).min(9);
    Difficulty {
        floor_hazard_chance: 10 + step * 3,
        platform_hazard_chance: 8 + step * 2,
        diamond_target: 3 + (step as usize).min(5),
    }
}

/// Generates a level grid and starting player position based on the level number.
///
/// # Arguments
/// * `level_num` - The level number, used as a seed for procedural generation.
///
/// # Returns
/// A tuple containing:
/// * The 2D grid of `Tile` elements.
/// * The starting (x, y) coordinates for the player.
pub fn generate_level(level_num: u32) -> ([[Tile; LEVEL_WIDTH]; LEVEL_HEIGHT], (f32, f32)) {
    let mut level = [[Tile::Empty; LEVEL_WIDTH]; LEVEL_HEIGHT];

    // Boundaries
    for x in 0..LEVEL_WIDTH {
        level[0][x] = Tile::Wall;
        level[LEVEL_HEIGHT - 1][x] = Tile::Wall;
    }
    for y in 0..LEVEL_HEIGHT {
        level[y][0] = Tile::Wall;
        level[y][LEVEL_WIDTH - 1] = Tile::Wall;
    }

    let mut rng = SimpleRng::new(level_num);

    let player_x = 2.0;
    let player_y = 17.99; // Start on top of the base platform

    // Base platform for player
    for x in 1..10 {
        level[18][x] = Tile::Wall;
    }

    let heights = [16, 12, 8, 4];
    let mut w1 = 0;
    let mut w1_start = 15;
    let mut w2 = 0;
    let mut w3 = 0;
    let mut w4 = 0;

    if !level_num.is_multiple_of(2) {
        // Archetype 1: Zig-zag (Classic)
        // H16: Left to Rightish
        w1_start = 15;
        w1 = rng.range(35, 55) as usize;
        for x in w1_start..w1 {
            level[16][x] = Tile::Wall;
        }

        // H12: Right to Leftish
        w2 = rng.range(25, 45) as usize;
        for x in w2..59 {
            level[12][x] = Tile::Wall;
        }

        // H8: Left to Rightish
        w3 = rng.range(35, 55) as usize;
        for x in 1..w3 {
            level[8][x] = Tile::Wall;
        }

        // H4: Right to Leftish
        w4 = rng.range(25, 45) as usize;
        for x in w4..59 {
            level[4][x] = Tile::Wall;
        }
    } else {
        // Archetype 2: Floating Islands
        for &h in &heights {
            let num_islands = rng.range(2, 4);
            for i in 0..num_islands {
                let start = rng.range(5 + i * 15, 15 + i * 15) as usize;
                let len = rng.range(5, 12) as usize;
                for x in start..(start + len).min(59) {
                    level[h][x] = Tile::Wall;
                }
                // Record some values for Trophy/Exit logic below if needed
                if h == 16 && i == 0 {
                    w1 = start + len;
                    w1_start = start;
                }
                if h == 12 && i == 0 {
                    w2 = start;
                }
                if h == 8 && i == 0 {
                    w3 = start + len;
                }
                if h == 4 && i == 0 {
                    w4 = start;
                }
            }
        }
        // Ensure some reasonable values for subsequent logic
        if w1 == 0 {
            w1 = 40;
        }
        if w2 == 0 {
            w2 = 20;
        }
        if w3 == 0 {
            w3 = 40;
        }
        if w4 == 0 {
            w4 = 20;
        }
    }

    // Trophy: on the top platform
    let mut trophy_candidates = Vec::new();
    for x in 1..LEVEL_WIDTH - 1 {
        if level[4][x] == Tile::Wall {
            trophy_candidates.push(x);
        }
    }
    let trophy_x = if !trophy_candidates.is_empty() {
        let idx = rng.range(0, trophy_candidates.len() as u32) as usize;
        trophy_candidates[idx]
    } else {
        // Fallback for safety
        rng.range(w4 as u32 + 2, 58) as usize
    };
    level[3][trophy_x] = Tile::Trophy;

    // Exit: far right of H16 or Ground
    let (exit_x, exit_y) = if rng.range(0, 2) == 0 {
        level[18][55] = Tile::Exit;
        (55, 18)
    } else {
        let ex = (w1 - 2).max(w1_start).min(58);
        level[15][ex] = Tile::Exit;
        (ex, 15)
    };

    // Hazards on floor
    let difficulty = difficulty_for_level(level_num);
    let floor_chance = difficulty.floor_hazard_chance;
    let mut last_floor_hazard_end: i32 = -10;
    for x in 15..50usize {
        // Keep some columns safe on the floor to allow traversal/recovery
        let is_valid = x % 10 != 0;
        if !is_valid || (x as i32) - last_floor_hazard_end < 4 {
            continue;
        }

        if rng.range(0, 100) < floor_chance {
            let size = if rng.range(0, 2) == 0 { 1 } else { 2 };
            let mut actual_size: usize = 0;
            for k in 0..size {
                let cur_x = x + k;
                if cur_x < 50 && cur_x % 10 != 0 {
                    actual_size += 1;
                } else {
                    break;
                }
            }

            if actual_size > 0 {
                // Rule: Not more than 4 in 15 block range
                let mut violation = false;
                for window_start in (x + actual_size).saturating_sub(15)..=x {
                    let mut count = 0;
                    for i in 0..15 {
                        let check_x = window_start + i;
                        if check_x < LEVEL_WIDTH
                            && ((check_x >= x && check_x < x + actual_size)
                                || level[LEVEL_HEIGHT - 1][check_x] == Tile::Hazard)
                        {
                            count += 1;
                        }
                    }
                    if count > 4 {
                        violation = true;
                        break;
                    }
                }

                if !violation {
                    for k in 0..actual_size {
                        level[LEVEL_HEIGHT - 1][x + k] = Tile::Hazard;
                    }
                    last_floor_hazard_end = (x + actual_size - 1) as i32;
                }
            }
        }
    }

    // Hazards on platforms (placed on top of the walls)
    let heights = [16, 12, 8, 4];
    for &h in &heights {
        let mut last_hazard_end: i32 = -10;
        for x in 5..55usize {
            let is_critical = |cx: usize| {
                (h == 16 && (cx >= w2.max(w1_start).saturating_sub(2) && cx <= w2.max(w1_start) + 2)) || // H16 -> H12 jump point
                (h == 12 && (cx >= w2.max(w1_start).saturating_sub(2) && cx <= w2.max(w1_start) + 2)) || // H16 -> H12 landing
                (h == 12 && (cx >= w3.saturating_sub(2) && cx <= w3 + 2)) || // H12 -> H8 jump point
                (h == 8 && (cx >= w3.saturating_sub(2) && cx <= w3 + 2)) ||  // H12 -> H8 landing
                (h == 8 && (cx >= w4.saturating_sub(2) && cx <= w4 + 2)) ||  // H8 -> H4 jump point
                (h == 4 && (cx >= w4.saturating_sub(2) && cx <= w4 + 2)) ||  // H8 -> H4 landing
                (h == 4 && (cx >= trophy_x.saturating_sub(1) && cx <= trophy_x + 1)) ||
                (h == exit_y + 1 && (cx >= exit_x.saturating_sub(1) && cx <= exit_x + 1))
            };

            let check_valid = |cx: usize| {
                (5..55).contains(&cx)
                    && !is_critical(cx)
                    && level[h][cx] == Tile::Wall
                    && level[h][cx - 1] == Tile::Wall
                    && level[h][cx + 1] == Tile::Wall
            };

            if !check_valid(x) || (x as i32) - last_hazard_end < 4 {
                continue;
            }

            if rng.range(0, 100) < difficulty.platform_hazard_chance {
                let size = if rng.range(0, 2) == 0 { 1 } else { 2 };
                let mut actual_size: usize = 0;
                for k in 0..size {
                    if check_valid(x + k) {
                        actual_size += 1;
                    } else {
                        break;
                    }
                }

                if actual_size > 0 {
                    let mut violation = false;
                    for window_start in (x + actual_size).saturating_sub(15)..=x {
                        let mut count = 0;
                        for i in 0..15 {
                            let check_x = window_start + i;
                            if check_x < LEVEL_WIDTH
                                && ((check_x >= x && check_x < x + actual_size)
                                    || level[h - 1][check_x] == Tile::Hazard)
                            {
                                count += 1;
                            }
                        }
                        if count > 4 {
                            violation = true;
                            break;
                        }
                    }

                    if !violation {
                        for k in 0..actual_size {
                            level[h - 1][x + k] = Tile::Hazard;
                        }
                        last_hazard_end = (x + actual_size - 1) as i32;
                    }
                }
            }
        }
    }

    // Diamonds: placed last (so hazards cannot overwrite them) on random
    // empty cells above platforms, guaranteeing the difficulty target
    // whenever enough candidate cells exist.
    let mut candidates: Vec<(usize, usize)> = Vec::new();
    for &h in &heights {
        for x in 2..LEVEL_WIDTH - 2 {
            if level[h][x] == Tile::Wall && level[h - 1][x] == Tile::Empty {
                candidates.push((x, h - 1));
            }
        }
    }
    // Fisher-Yates shuffle with the level RNG for determinism.
    for i in (1..candidates.len()).rev() {
        let j = rng.range(0, (i + 1) as u32) as usize;
        candidates.swap(i, j);
    }
    for &(x, y) in candidates.iter().take(difficulty.diamond_target) {
        level[y][x] = Tile::Diamond;
    }

    (level, (player_x, player_y))
}

#[cfg(test)]
mod config_tests {
    use super::*;

    #[test]
    fn partial_config_uses_defaults_for_the_rest() {
        let config = Config::from_toml_str("max_level = 3").unwrap();
        assert_eq!(config.max_level, 3);
        assert_eq!(config.physics.gravity, 80.0);
        assert!(config.keys.left.contains(&"Left".to_string()));
    }

    #[test]
    fn partial_physics_config_uses_defaults_for_the_rest() {
        let config = Config::from_toml_str("[physics]\ngravity = 40.0").unwrap();
        assert_eq!(config.physics.gravity, 40.0);
        assert_eq!(config.physics.target_vx, 30.0);
    }

    #[test]
    fn max_level_zero_is_rejected_not_a_panic() {
        let err = Config::from_toml_str("max_level = 0").unwrap_err();
        assert!(err.contains("max_level"));
    }

    #[test]
    fn invalid_physics_and_keys_are_rejected() {
        assert!(Config::from_toml_str("[physics]\ngravity = -1.0").is_err());
        assert!(Config::from_toml_str("[keys]\nleft = [\"Banana\"]").is_err());
        assert!(Config::from_toml_str("[keys]\nquit = []").is_err());
        assert!(Config::from_toml_str("this is not toml = =").is_err());
    }
}

#[cfg(test)]
mod generation_tests {
    use super::*;

    fn count(level: &[[Tile; LEVEL_WIDTH]; LEVEL_HEIGHT], tile: Tile) -> usize {
        level.iter().flatten().filter(|&&t| t == tile).count()
    }

    #[test]
    fn generation_is_deterministic() {
        for seed in [1, 2, 3, 42, 1000] {
            let (a, spawn_a) = generate_level(seed);
            let (b, spawn_b) = generate_level(seed);
            assert_eq!(a, b, "seed {seed} generated different levels");
            assert_eq!(spawn_a, spawn_b);
        }
    }

    #[test]
    fn different_seeds_generate_different_levels() {
        let (a, _) = generate_level(1);
        let (b, _) = generate_level(2);
        let (c, _) = generate_level(3);
        assert_ne!(a, b);
        assert_ne!(a, c);
    }

    #[test]
    fn generation_invariants_hold_for_many_seeds() {
        for seed in 1..=1000u32 {
            let (level, (px, py)) = generate_level(seed);

            // Borders are solid (floor may contain hazards).
            for x in 0..LEVEL_WIDTH {
                assert_eq!(level[0][x], Tile::Wall, "seed {seed} top border");
                assert!(
                    matches!(level[LEVEL_HEIGHT - 1][x], Tile::Wall | Tile::Hazard),
                    "seed {seed} bottom border"
                );
            }
            for y in 0..LEVEL_HEIGHT {
                assert_eq!(level[y][0], Tile::Wall, "seed {seed} left border");
                assert_eq!(
                    level[y][LEVEL_WIDTH - 1],
                    Tile::Wall,
                    "seed {seed} right border"
                );
            }

            // Exactly one trophy and one exit, each supported by a platform.
            assert_eq!(count(&level, Tile::Trophy), 1, "seed {seed} trophy count");
            assert_eq!(count(&level, Tile::Exit), 1, "seed {seed} exit count");
            for y in 0..LEVEL_HEIGHT {
                for x in 0..LEVEL_WIDTH {
                    if matches!(level[y][x], Tile::Trophy | Tile::Exit) {
                        assert_eq!(
                            level[y + 1][x],
                            Tile::Wall,
                            "seed {seed} unsupported {:?} at ({x}, {y})",
                            level[y][x]
                        );
                    }
                }
            }

            // Spawn is safe and supported.
            let (sx, sy) = (px.floor() as usize, py.floor() as usize);
            assert!(
                matches!(level[sy][sx], Tile::Empty),
                "seed {seed} spawn tile {:?}",
                level[sy][sx]
            );
            assert_eq!(level[sy + 1][sx], Tile::Wall, "seed {seed} spawn support");

            // Hazard runs are at most 2 wide on any row.
            for y in 0..LEVEL_HEIGHT {
                let mut run = 0;
                for x in 0..LEVEL_WIDTH {
                    if level[y][x] == Tile::Hazard {
                        run += 1;
                        assert!(run <= 2, "seed {seed} hazard run of {run} at y={y}");
                    } else {
                        run = 0;
                    }
                }
            }

            // At most 8 diamonds are attempted.
            assert!(
                count(&level, Tile::Diamond) <= 8,
                "seed {seed} diamond count"
            );
        }
    }
}

#[cfg(test)]
mod difficulty_tests {
    use super::*;

    #[test]
    fn difficulty_scales_and_caps() {
        let d1 = difficulty_for_level(1);
        let d5 = difficulty_for_level(5);
        let d10 = difficulty_for_level(10);
        let d99 = difficulty_for_level(99);
        assert!(d1.floor_hazard_chance < d5.floor_hazard_chance);
        assert!(d5.floor_hazard_chance < d10.floor_hazard_chance);
        assert_eq!(d10, d99);
        assert!(d1.diamond_target < d10.diamond_target);
    }

    #[test]
    fn diamond_target_is_guaranteed() {
        for seed in 1..=200u32 {
            let (level, _) = generate_level(seed);
            let diamonds = level
                .iter()
                .flatten()
                .filter(|&&t| t == Tile::Diamond)
                .count();
            assert_eq!(
                diamonds,
                difficulty_for_level(seed).diamond_target,
                "seed {seed}"
            );
        }
    }
}

/// Deterministic seed for the daily level, from days since the Unix epoch.
/// Everyone playing on the same (UTC) day gets the same level.
pub fn daily_seed(days_since_epoch: u64) -> u32 {
    let mut rng = SimpleRng::new((days_since_epoch % (u32::MAX as u64)) as u32);
    // Avoid small seeds, which are the campaign levels.
    100_000 + rng.next_u32() % 900_000
}

#[cfg(test)]
mod seed_tests {
    use super::*;

    #[test]
    fn daily_seed_is_deterministic_and_varies_by_day() {
        assert_eq!(daily_seed(20_000), daily_seed(20_000));
        assert_ne!(daily_seed(20_000), daily_seed(20_001));
        assert!(daily_seed(20_000) >= 100_000);
    }
}

/// Result of physics-based level validation.
#[derive(Debug, Clone, PartialEq)]
pub struct ValidationReport {
    /// Trophy can be reached from spawn without touching a hazard.
    pub trophy_reachable: bool,
    /// Exit can be reached after collecting the trophy.
    pub exit_reachable: bool,
    /// Diamonds reachable from spawn (with or without the trophy).
    pub diamonds_reachable: usize,
    /// Total diamonds in the level.
    pub diamonds_total: usize,
}

impl ValidationReport {
    /// A level is solvable when the trophy, then the exit, can be reached.
    pub fn is_solvable(&self) -> bool {
        self.trophy_reachable && self.exit_reachable
    }
}

type Cell = (usize, usize);

fn tile_at(level: &[[Tile; LEVEL_WIDTH]; LEVEL_HEIGHT], x: f32, y: f32) -> Option<Tile> {
    let (tx, ty) = (x.floor() as i32, y.floor() as i32);
    if tx < 0 || tx >= LEVEL_WIDTH as i32 || ty < 0 || ty >= LEVEL_HEIGHT as i32 {
        None
    } else {
        Some(level[ty as usize][tx as usize])
    }
}

fn is_wall(level: &[[Tile; LEVEL_WIDTH]; LEVEL_HEIGHT], x: f32, y: f32) -> bool {
    tile_at(level, x, y).is_none_or(|t| t == Tile::Wall)
}

fn is_standable(level: &[[Tile; LEVEL_WIDTH]; LEVEL_HEIGHT], cell: Cell) -> bool {
    let (x, y) = cell;
    y + 1 < LEVEL_HEIGHT
        && level[y][x] != Tile::Wall
        && level[y][x] != Tile::Hazard
        && level[y + 1][x] == Tile::Wall
}

/// Outcome of one simulated trajectory from a standable cell.
#[derive(Default)]
struct Trajectory {
    landing: Option<Cell>,
    touched_trophy: bool,
    /// Exit touched at a point where the trophy was already held
    /// (either before the trajectory or earlier within it).
    touched_exit_with_trophy: bool,
    touched_exit: bool,
    diamonds: Vec<Cell>,
}

/// Simulates one jump/fall arc using the game's physics constants and
/// collision rules (point player, axis-separated movement, substeps).
#[allow(clippy::too_many_arguments)]
fn simulate(
    level: &[[Tile; LEVEL_WIDTH]; LEVEL_HEIGHT],
    physics: &PhysicsConfig,
    start: Cell,
    start_x_offset: f32,
    initial_vx: f32,
    jump: bool,
    air_dir: f32,
    hold_jump: bool,
    has_trophy: bool,
) -> Trajectory {
    let dt = 1.0 / 240.0;
    let mut x = start.0 as f32 + start_x_offset;
    let mut y = start.1 as f32 + 0.99;
    let mut vx = initial_vx;
    let mut vy = if jump { physics.jump_vy } else { 0.0 };
    let mut out = Trajectory::default();
    let mut trophy = has_trophy;
    let mut airborne = jump;

    for _ in 0..(240 * 3) {
        // Air control / friction, mirroring Game::update.
        if air_dir != 0.0 {
            let target = air_dir * physics.target_vx;
            if vx < target {
                vx = (vx + physics.accel_air * dt).min(target);
            } else if vx > target {
                vx = (vx - physics.accel_air * dt).max(target);
            }
        } else if vx > 0.0 {
            vx = (vx - physics.friction * 0.5 * dt).max(0.0);
        } else if vx < 0.0 {
            vx = (vx + physics.friction * 0.5 * dt).min(0.0);
        }

        let gravity = if vy < 0.0 && !hold_jump {
            physics.gravity * physics.jump_release_gravity_mult
        } else {
            physics.gravity
        };
        vy = (vy + gravity * dt).min(physics.max_fall_speed);

        // Vertical movement and collision.
        let next_y = y + vy * dt;
        if is_wall(level, x, next_y) {
            if vy > 0.0 {
                y = next_y.floor() - 0.01;
                if airborne {
                    let cell = (x.floor() as usize, y.floor() as usize);
                    if is_standable(level, cell) {
                        out.landing = Some(cell);
                    }
                    return out;
                }
            } else {
                y = next_y.floor() + 1.0;
            }
            vy = 0.0;
        } else {
            y = next_y;
            if !is_wall(level, x, y + 0.1) {
                airborne = true;
            }
        }

        // Horizontal movement and collision.
        let next_x = x + vx * dt;
        if is_wall(level, next_x, y) {
            vx = 0.0;
            x = if next_x > x {
                next_x.floor() - 0.01
            } else {
                next_x.floor() + 1.0
            };
        } else {
            x = next_x;
        }

        // Tile interaction at the player's cell.
        match tile_at(level, x, y) {
            Some(Tile::Hazard) => return out, // died: no landing, no carry-over
            Some(Tile::Trophy) => {
                out.touched_trophy = true;
                trophy = true;
            }
            Some(Tile::Exit) => {
                out.touched_exit = true;
                if trophy {
                    out.touched_exit_with_trophy = true;
                }
            }
            Some(Tile::Diamond) => {
                let cell = (x.floor() as usize, y.floor() as usize);
                if !out.diamonds.contains(&cell) {
                    out.diamonds.push(cell);
                }
            }
            _ => {}
        }
        if out.touched_exit_with_trophy {
            return out;
        }
    }
    out
}

/// Validates a level by simulating the game's actual physics.
///
/// Reachability is explored over standable cells: walking to adjacent
/// standable cells, plus simulated jump/fall trajectories with a range of
/// take-off speeds, air-control directions and jump holds. Unlike a grid
/// BFS, trajectories cannot pass through ceilings or walls, and hazards
/// end a trajectory. This is conservative: it may miss exotic manoeuvres
/// (for example coyote-time jumps after walking off an edge at partial
/// speed), so a level it accepts is genuinely solvable, while a level it
/// rejects is *probably* unsolvable.
pub fn validate_level(
    level: &[[Tile; LEVEL_WIDTH]; LEVEL_HEIGHT],
    spawn: (f32, f32),
    config: &Config,
) -> ValidationReport {
    let physics = &config.physics;
    let diamonds_total = level
        .iter()
        .flatten()
        .filter(|&&t| t == Tile::Diamond)
        .count();
    let mut report = ValidationReport {
        trophy_reachable: false,
        exit_reachable: false,
        diamonds_reachable: 0,
        diamonds_total,
    };

    let start = (spawn.0.floor() as usize, spawn.1.floor() as usize);
    if !is_standable(level, start) {
        return report;
    }

    use std::collections::{HashSet, VecDeque};
    let mut visited: HashSet<(Cell, bool)> = HashSet::new();
    let mut queue: VecDeque<(Cell, bool)> = VecDeque::new();
    let mut diamonds_seen: HashSet<Cell> = HashSet::new();
    visited.insert((start, false));
    queue.push_back((start, false));

    while let Some((cell, has_trophy)) = queue.pop_front() {
        if level[cell.1][cell.0] == Tile::Trophy {
            report.trophy_reachable = true;
        }
        if has_trophy && level[cell.1][cell.0] == Tile::Exit {
            report.exit_reachable = true;
        }
        if level[cell.1][cell.0] == Tile::Diamond {
            diamonds_seen.insert(cell);
        }

        let mut enqueue = |next: Cell, trophy: bool, queue: &mut VecDeque<(Cell, bool)>| {
            if visited.insert((next, trophy)) {
                queue.push_back((next, trophy));
            }
        };

        // Walk to adjacent standable cells.
        for dx in [-1i32, 1] {
            let nx = cell.0 as i32 + dx;
            if nx >= 0 && nx < LEVEL_WIDTH as i32 {
                let next = (nx as usize, cell.1);
                if is_standable(level, next) {
                    let trophy = has_trophy || level[next.1][next.0] == Tile::Trophy;
                    enqueue(next, trophy, &mut queue);
                }
            }
        }

        // Simulated jump and fall trajectories.
        let speeds = [
            -physics.target_vx,
            -physics.target_vx / 2.0,
            0.0,
            physics.target_vx / 2.0,
            physics.target_vx,
        ];
        for &vx in &speeds {
            for air_dir in [-1.0f32, 0.0, 1.0] {
                for hold in [true, false] {
                    let traj = simulate(
                        level, physics, cell, 0.5, vx, true, air_dir, hold, has_trophy,
                    );
                    if traj.touched_trophy {
                        report.trophy_reachable = true;
                    }
                    if traj.touched_exit_with_trophy {
                        report.exit_reachable = true;
                    }
                    diamonds_seen.extend(traj.diamonds.iter().copied());
                    if let Some(landing) = traj.landing {
                        enqueue(landing, has_trophy || traj.touched_trophy, &mut queue);
                    }
                }
            }
        }
        // Walk-off falls from each edge of the cell.
        for (offset, vx) in [(0.01f32, -physics.target_vx), (0.99, physics.target_vx)] {
            for air_dir in [-1.0f32, 0.0, 1.0] {
                let traj = simulate(
                    level, physics, cell, offset, vx, false, air_dir, true, has_trophy,
                );
                if traj.touched_trophy {
                    report.trophy_reachable = true;
                }
                if traj.touched_exit_with_trophy {
                    report.exit_reachable = true;
                }
                diamonds_seen.extend(traj.diamonds.iter().copied());
                if let Some(landing) = traj.landing {
                    enqueue(landing, has_trophy || traj.touched_trophy, &mut queue);
                }
            }
        }
    }

    report.diamonds_reachable = diamonds_seen.len();
    report
}

#[cfg(test)]
mod validator_tests {
    use super::*;

    fn bordered_level() -> [[Tile; LEVEL_WIDTH]; LEVEL_HEIGHT] {
        let mut level = [[Tile::Empty; LEVEL_WIDTH]; LEVEL_HEIGHT];
        for x in 0..LEVEL_WIDTH {
            level[0][x] = Tile::Wall;
            level[LEVEL_HEIGHT - 1][x] = Tile::Wall;
        }
        for y in 0..LEVEL_HEIGHT {
            level[y][0] = Tile::Wall;
            level[y][LEVEL_WIDTH - 1] = Tile::Wall;
        }
        level
    }

    #[test]
    fn flat_level_is_solvable() {
        let mut level = bordered_level();
        level[18][10] = Tile::Trophy;
        level[18][20] = Tile::Exit;
        level[18][15] = Tile::Diamond;
        let report = validate_level(&level, (2.0, 18.99), &Config::default());
        assert!(report.is_solvable(), "{report:?}");
        assert_eq!(report.diamonds_reachable, 1);
    }

    #[test]
    fn sealed_trophy_is_not_solvable() {
        let mut level = bordered_level();
        // Trophy boxed in by walls on all sides.
        level[18][30] = Tile::Trophy;
        level[17][29] = Tile::Wall;
        level[17][30] = Tile::Wall;
        level[17][31] = Tile::Wall;
        level[18][29] = Tile::Wall;
        level[18][31] = Tile::Wall;
        level[18][20] = Tile::Exit;
        let report = validate_level(&level, (2.0, 18.99), &Config::default());
        assert!(!report.trophy_reachable, "{report:?}");
        assert!(!report.is_solvable());
    }

    #[test]
    fn ceiling_blocks_jump_that_grid_bfs_would_allow() {
        let mut level = bordered_level();
        // Platform 4 tiles up (jumpable height) but with a solid ceiling
        // directly above the whole floor, so no arc can get through.
        for x in 1..LEVEL_WIDTH - 1 {
            level[15][x] = Tile::Wall;
        }
        for x in 40..50 {
            level[14][x] = Tile::Wall;
        }
        level[13][45] = Tile::Trophy;
        level[18][20] = Tile::Exit;
        let report = validate_level(&level, (2.0, 18.99), &Config::default());
        assert!(!report.trophy_reachable, "{report:?}");
    }

    #[test]
    fn hazard_floor_must_be_jumped_not_walked() {
        let mut level = bordered_level();
        level[18][10] = Tile::Trophy;
        level[18][20] = Tile::Exit;
        // Two hazards on the floor between spawn and trophy: jumpable.
        level[18][5] = Tile::Hazard;
        level[18][6] = Tile::Hazard;
        let report = validate_level(&level, (2.0, 18.99), &Config::default());
        assert!(report.is_solvable(), "{report:?}");
    }

    #[test]
    fn campaign_levels_are_solvable() {
        for seed in 1..=10 {
            let (level, spawn) = generate_level(seed);
            let report = validate_level(&level, spawn, &Config::default());
            assert!(report.is_solvable(), "seed {seed}: {report:?}");
        }
    }
}

/// Persistent player progress: high score, unlocked level, best times.
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(default)]
pub struct SaveData {
    pub high_score: i32,
    pub unlocked_level: u32,
    /// Best completion time in seconds, keyed by level/seed number.
    pub best_times: std::collections::BTreeMap<String, f32>,
}

impl Default for SaveData {
    fn default() -> Self {
        SaveData {
            high_score: 0,
            unlocked_level: 1,
            best_times: std::collections::BTreeMap::new(),
        }
    }
}

impl SaveData {
    /// Default save location: $XDG_DATA_HOME/rustydave/save.toml,
    /// ~/.local/share/rustydave/save.toml, or %APPDATA% on Windows.
    pub fn default_path() -> Option<std::path::PathBuf> {
        if let Ok(dir) = std::env::var("XDG_DATA_HOME")
            && !dir.is_empty()
        {
            return Some(std::path::PathBuf::from(dir).join("rustydave/save.toml"));
        }
        if let Ok(dir) = std::env::var("APPDATA")
            && !dir.is_empty()
        {
            return Some(std::path::PathBuf::from(dir).join("rustydave/save.toml"));
        }
        std::env::var("HOME")
            .ok()
            .filter(|h| !h.is_empty())
            .map(|h| std::path::PathBuf::from(h).join(".local/share/rustydave/save.toml"))
    }

    pub fn load_from(path: &std::path::Path) -> Self {
        fs::read_to_string(path)
            .ok()
            .and_then(|content| toml::from_str(&content).ok())
            .unwrap_or_default()
    }

    pub fn save_to(&self, path: &std::path::Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let content = toml::to_string(self).map_err(|e| e.to_string())?;
        fs::write(path, content).map_err(|e| e.to_string())
    }

    /// Records a level completion; returns true if it was a new best time.
    pub fn record_completion(&mut self, level: u32, time_secs: f32, score: i32) -> bool {
        self.high_score = self.high_score.max(score);
        self.unlocked_level = self.unlocked_level.max(level + 1);
        let key = level.to_string();
        let best = self.best_times.entry(key).or_insert(f32::MAX);
        if time_secs < *best {
            *best = time_secs;
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod save_tests {
    use super::*;

    #[test]
    fn save_round_trip_and_best_times() {
        let dir = std::env::temp_dir().join(format!("rustydave-test-{}", std::process::id()));
        let path = dir.join("save.toml");
        let mut save = SaveData::default();
        assert!(save.record_completion(3, 42.5, 1500));
        assert!(!save.record_completion(3, 50.0, 1200));
        assert!(save.record_completion(3, 40.0, 1600));
        save.save_to(&path).unwrap();
        let loaded = SaveData::load_from(&path);
        assert_eq!(loaded, save);
        assert_eq!(loaded.unlocked_level, 4);
        assert_eq!(loaded.high_score, 1600);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn missing_or_corrupt_save_is_default() {
        let path = std::path::Path::new("/nonexistent/rustydave/save.toml");
        assert_eq!(SaveData::load_from(path), SaveData::default());
    }
}

/// A colour with a truecolor value and a 16-colour ANSI fallback code.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PaletteColor {
    pub rgb: (u8, u8, u8),
    pub ansi: u8,
}

const fn pc(r: u8, g: u8, b: u8, ansi: u8) -> PaletteColor {
    PaletteColor {
        rgb: (r, g, b),
        ansi,
    }
}

/// Visual theme for a level. Purely cosmetic; never affects gameplay.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Theme {
    pub name: &'static str,
    pub wall: PaletteColor,
    pub wall_top: PaletteColor,
    pub hazard: PaletteColor,
    pub trophy: PaletteColor,
    pub exit: PaletteColor,
    pub diamond: PaletteColor,
    pub dave: PaletteColor,
    pub accent: PaletteColor,
    pub background: PaletteColor,
    pub silhouette: PaletteColor,
}

pub const THEMES: [Theme; 5] = [
    Theme {
        name: "Cave",
        wall: pc(70, 90, 160, 34),
        wall_top: pc(130, 160, 230, 94),
        hazard: pc(230, 60, 60, 31),
        trophy: pc(250, 210, 60, 33),
        exit: pc(60, 220, 120, 32),
        diamond: pc(220, 110, 240, 35),
        dave: pc(60, 220, 230, 36),
        accent: pc(200, 120, 255, 35),
        background: pc(16, 18, 34, 30),
        silhouette: pc(34, 40, 70, 90),
    },
    Theme {
        name: "Forest",
        wall: pc(90, 130, 70, 32),
        wall_top: pc(150, 210, 110, 92),
        hazard: pc(240, 90, 60, 31),
        trophy: pc(250, 210, 60, 33),
        exit: pc(255, 240, 160, 93),
        diamond: pc(110, 220, 255, 96),
        dave: pc(255, 180, 80, 93),
        accent: pc(140, 230, 140, 92),
        background: pc(14, 30, 22, 30),
        silhouette: pc(30, 60, 42, 90),
    },
    Theme {
        name: "Lava",
        wall: pc(120, 70, 60, 31),
        wall_top: pc(240, 130, 60, 91),
        hazard: pc(255, 60, 40, 91),
        trophy: pc(255, 230, 120, 93),
        exit: pc(120, 255, 200, 96),
        diamond: pc(255, 160, 220, 95),
        dave: pc(120, 230, 255, 96),
        accent: pc(255, 150, 80, 93),
        background: pc(34, 14, 14, 30),
        silhouette: pc(70, 32, 28, 90),
    },
    Theme {
        name: "Ice",
        wall: pc(120, 170, 220, 94),
        wall_top: pc(220, 245, 255, 97),
        hazard: pc(240, 80, 120, 95),
        trophy: pc(250, 210, 60, 33),
        exit: pc(80, 255, 170, 92),
        diamond: pc(170, 140, 255, 95),
        dave: pc(255, 120, 90, 91),
        accent: pc(170, 225, 255, 96),
        background: pc(18, 28, 44, 30),
        silhouette: pc(44, 66, 96, 90),
    },
    Theme {
        name: "Night",
        wall: pc(90, 80, 150, 35),
        wall_top: pc(170, 150, 240, 95),
        hazard: pc(255, 90, 90, 91),
        trophy: pc(255, 225, 100, 93),
        exit: pc(110, 255, 190, 92),
        diamond: pc(140, 240, 255, 96),
        dave: pc(255, 210, 120, 93),
        accent: pc(190, 170, 255, 95),
        background: pc(10, 10, 26, 30),
        silhouette: pc(30, 30, 58, 90),
    },
];

/// Theme for a level/seed number: campaign levels cycle through themes.
pub fn theme_for_level(level: u32) -> &'static Theme {
    &THEMES[((level.max(1) - 1) % THEMES.len() as u32) as usize]
}

#[cfg(test)]
mod theme_tests {
    use super::*;

    #[test]
    fn themes_cycle_by_level() {
        assert_eq!(theme_for_level(1).name, "Cave");
        assert_eq!(theme_for_level(2).name, "Forest");
        assert_eq!(theme_for_level(6).name, "Cave");
        assert_eq!(theme_for_level(0).name, "Cave");
    }
}

/// Returns a seed whose generated level is provably solvable. Most seeds
/// pass as-is; for the rare seed the validator cannot prove (or that is
/// genuinely unsolvable), deterministically falls back to offset seeds so
/// daily/endless/seed modes never serve an impossible level.
pub fn solvable_seed_for(level: u32, config: &Config) -> u32 {
    for attempt in 0..50u32 {
        let candidate = level.wrapping_add(attempt.wrapping_mul(100_000));
        let (grid, spawn) = generate_level(candidate);
        let report = validate_level(&grid, spawn, config);
        if report.trophy_reachable && report.exit_reachable {
            return candidate;
        }
    }
    level
}

#[cfg(test)]
mod solvable_seed_tests {
    use super::*;

    #[test]
    fn known_hard_seeds_get_solvable_fallback() {
        let config = Config::default();
        for level in [1u32, 372, 486] {
            let seed = solvable_seed_for(level, &config);
            let (grid, spawn) = generate_level(seed);
            let report = validate_level(&grid, spawn, &config);
            assert!(
                report.trophy_reachable && report.exit_reachable,
                "level {level} seed {seed}"
            );
        }
        // Campaign levels are already solvable, so no fallback.
        assert_eq!(solvable_seed_for(1, &config), 1);
    }
}
