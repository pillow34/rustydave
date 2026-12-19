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
        }
    }
}

impl Default for Config {
    fn default() -> Self {
        Config {
            max_level: default_max_level(),
            physics: PhysicsConfig::default(),
            keys: KeysConfig::default(),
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
        let key_lists: [(&str, &[String]); 5] = [
            ("keys.left", &self.keys.left),
            ("keys.right", &self.keys.right),
            ("keys.jump", &self.keys.jump),
            ("keys.quit", &self.keys.quit),
            ("keys.restart", &self.keys.restart),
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

    // Diamonds placement
    for _ in 0..8 {
        let h = heights[rng.range(0, heights.len() as u32) as usize];
        let dx = rng.range(2, 58) as usize;
        if level[h][dx] == Tile::Wall && level[h - 1][dx] == Tile::Empty {
            level[h - 1][dx] = Tile::Diamond;
        }
    }

    // Hazards on floor
    let floor_chance = if level_num == 1 { 10 } else { 30 };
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

            if rng.range(0, 100) < 15 {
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
