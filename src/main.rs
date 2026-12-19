use crossterm::{
    cursor,
    event::{
        self, Event, KeyCode, KeyEventKind, KeyModifiers, KeyboardEnhancementFlags,
        PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags,
    },
    execute, queue,
    style::Print,
    terminal::{
        self, Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode,
        enable_raw_mode, supports_keyboard_enhancement,
    },
};
use std::collections::{HashMap, HashSet};
use std::io::{self, Write};
use std::time::{Duration, Instant};

use rustydave::{
    Config, LEVEL_HEIGHT, LEVEL_WIDTH, PaletteColor, SaveData, Tile, daily_seed, generate_level,
    solvable_seed_for, theme_for_level,
};

/// Tracks currently held keys and keys newly pressed this frame.
///
/// Terminals with keyboard enhancement report key releases, so held keys are
/// removed exactly. Terminals without it only send presses (with OS key
/// repeat while held), so a key is treated as held for a short window after
/// its last press/repeat event and then expires. Without this, keys stick
/// forever on those terminals.
struct InputState {
    held: HashMap<KeyCode, Instant>,
    newly_pressed: HashSet<KeyCode>,
    release_events: bool,
}

impl InputState {
    /// How long a key counts as held after its last press when the terminal
    /// does not report releases. Long enough to bridge the OS key-repeat
    /// delay in most setups, short enough that Dave stops soon after release.
    const EXPIRY: Duration = Duration::from_millis(350);

    fn new(release_events: bool) -> Self {
        InputState {
            held: HashMap::new(),
            newly_pressed: HashSet::new(),
            release_events,
        }
    }

    fn press(&mut self, code: KeyCode, now: Instant, repeat: bool) {
        if !repeat && !self.held.contains_key(&code) {
            self.newly_pressed.insert(code);
        }
        self.held.insert(code, now);
    }

    fn release(&mut self, code: KeyCode) {
        self.held.remove(&code);
    }

    /// Expire stale keys (no-release terminals only) and return the held set.
    fn held_keys(&mut self, now: Instant) -> HashSet<KeyCode> {
        if !self.release_events {
            self.held
                .retain(|_, last| now.duration_since(*last) < Self::EXPIRY);
        }
        self.held.keys().copied().collect()
    }

    /// Keys pressed for the first time since the last call.
    fn take_newly_pressed(&mut self) -> HashSet<KeyCode> {
        std::mem::take(&mut self.newly_pressed)
    }
}

/// Represents the player character, Dave.
struct Player {
    /// Horizontal position.
    x: f32,
    /// Vertical position.
    y: f32,
    /// Horizontal velocity.
    vx: f32,
    /// Vertical velocity.
    vy: f32,
    /// Whether Dave is currently standing on solid ground.
    on_ground: bool,
    /// Whether Dave has collected the trophy for the current level.
    has_trophy: bool,
    /// Timer for coyote time (jumping after leaving a platform).
    coyote_timer: f32,
    /// Timer for jump buffering (inputting jump before landing).
    jump_buffer_timer: f32,
}

/// Which screen the game is showing.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Screen {
    Title,
    Playing,
    Paused,
    GameOver,
    Victory,
}

/// A purely visual particle (sparkle, dust, burst).
#[derive(Debug, Clone)]
struct Particle {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    life: f32,
    glyph: &'static str,
    color: PaletteColor,
}

/// The main game state and engine.
struct Game {
    /// The 2D grid of tiles for the current level.
    level: [[Tile; LEVEL_WIDTH]; LEVEL_HEIGHT],
    /// The player character.
    player: Player,
    /// Whether the game is currently running.
    running: bool,
    /// Whether the player has won the entire game.
    won: bool,
    /// Whether the player is currently dead.
    is_dead: bool,
    /// Whether the player has completed the current level.
    level_complete: bool,
    /// The current level number.
    current_level: u32,
    /// Status message displayed at the bottom of the screen.
    message: String,
    /// Timer for death animation/delay (seconds).
    death_timer: f32,
    /// Timer for level start delay (seconds).
    start_timer: f32,
    /// Current configuration loaded from config.toml or defaults.
    config: Config,
    /// Current number of lives remaining.
    lives: i32,
    /// Current player score.
    score: i32,
    /// Whether to use ASCII graphics (2-char wide) or older graphics (1-char wide).
    use_ascii: bool,
    /// Endless mode: keep generating levels past max_level instead of winning.
    endless: bool,
    /// Level/seed the run started at (game-over restart returns here).
    start_level: u32,
    screen: Screen,
    /// Seconds spent in the current level (for best times).
    level_time: f32,
    /// Frame counter driving animations.
    frame: u64,
    save: SaveData,
    save_path: Option<std::path::PathBuf>,
    /// A sound event happened this frame (terminal bell if enabled).
    pending_bell: bool,
    prev_frame: Option<Frame>,
    truecolor: bool,
    facing: i8,
    particles: Vec<Particle>,
    transition_timer: f32,
    shake_timer: f32,
}

impl Game {
    /// Creates a new game instance, starting at the specified level.
    #[cfg(test)]
    fn new(start_level: u32, config: Config, use_ascii: bool) -> Self {
        let mut game = Self::new_with_mode(start_level, config, use_ascii, false);
        game.screen = Screen::Playing;
        game
    }

    fn new_with_mode(start_level: u32, config: Config, use_ascii: bool, endless: bool) -> Self {
        let mut game = Game {
            level: [[Tile::Empty; LEVEL_WIDTH]; LEVEL_HEIGHT],
            player: Player {
                x: 2.0,
                y: 18.0,
                vx: 0.0,
                vy: 0.0,
                on_ground: false,
                has_trophy: false,
                coyote_timer: 0.0,
                jump_buffer_timer: 0.0,
            },
            running: true,
            won: false,
            is_dead: false,
            level_complete: false,
            current_level: start_level,
            message: format!(
                "Level {}: Find the Trophy (*) and then reach the Exit (E)!",
                start_level
            ),
            death_timer: 0.0,
            start_timer: 0.5,
            config,
            lives: 3,
            score: 0,
            use_ascii,
            endless,
            start_level,
            screen: Screen::Title,
            level_time: 0.0,
            frame: 0,
            save: SaveData::default(),
            save_path: None,
            pending_bell: false,
            prev_frame: None,
            truecolor: std::env::var("COLORTERM")
                .map(|v| v == "truecolor" || v == "24bit")
                .unwrap_or(false),
            facing: 1,
            particles: Vec::new(),
            transition_timer: 0.4,
            shake_timer: 0.0,
        };
        game.init_level();
        game
    }

    fn spawn_particles(
        &mut self,
        x: f32,
        y: f32,
        glyph: &'static str,
        color: PaletteColor,
        count: usize,
    ) {
        if !self.config.accessibility.animations {
            return;
        }
        for i in 0..count {
            let angle = (i as f32 / count as f32) * std::f32::consts::TAU;
            let speed = 3.0 + (i % 3) as f32;
            self.particles.push(Particle {
                x,
                y,
                vx: angle.cos() * speed,
                vy: angle.sin() * speed - 1.0,
                life: 0.5,
                glyph,
                color,
            });
        }
    }

    fn persist_save(&self) {
        if let Some(path) = &self.save_path {
            let _ = self.save.save_to(path);
        }
    }

    /// Initializes or re-initializes the level based on `current_level`.
    /// Generates a new procedural layout and positions the player.
    fn init_level(&mut self) {
        let seed = solvable_seed_for(self.current_level, &self.config);
        let (level, (px, py)) = generate_level(seed);
        self.level = level;
        self.player.x = px;
        self.player.y = py;
    }

    /// Resets the game state for the current level or restarts the game if all lives are lost.
    fn reset(&mut self) {
        if self.lives <= 0 {
            self.lives = 3;
            self.score = 0;
            self.current_level = self.start_level;
        }
        self.player.vx = 0.0;
        self.player.vy = 0.0;
        self.player.on_ground = false;
        self.player.has_trophy = false;
        self.player.coyote_timer = 0.0;
        self.player.jump_buffer_timer = 0.0;
        self.is_dead = false;
        self.won = false;
        self.level_complete = false;
        self.death_timer = 0.0;
        self.start_timer = 0.5;
        self.level_time = 0.0;
        self.particles.clear();
        self.transition_timer = 0.4;
        self.screen = Screen::Playing;
        self.init_level();
        self.message = format!(
            "Level {}: Find the Trophy (*) and then reach the Exit (E)!",
            self.current_level
        );
    }

    /// Updates the game state based on elapsed time (`dt`) and keyboard input.
    /// Handles physics, movement, collisions, and interactions.
    fn update(&mut self, dt: f32, keys: &HashSet<KeyCode>, newly_pressed: &HashSet<KeyCode>) {
        let restart_pressed = newly_pressed
            .iter()
            .any(|&k| self.config.key_matches(k, &self.config.keys.restart));
        let pause_pressed = newly_pressed
            .iter()
            .any(|&k| self.config.key_matches(k, &self.config.keys.pause));

        match self.screen {
            Screen::Title => {
                if restart_pressed {
                    self.screen = Screen::Playing;
                }
                return;
            }
            Screen::Paused => {
                if pause_pressed || restart_pressed {
                    self.screen = Screen::Playing;
                }
                return;
            }
            Screen::GameOver | Screen::Victory => {
                if restart_pressed {
                    self.lives = 0; // force full run restart in reset()
                    self.reset();
                }
                return;
            }
            Screen::Playing => {
                if pause_pressed {
                    self.screen = Screen::Paused;
                    return;
                }
            }
        }
        self.frame += 1;
        self.transition_timer = (self.transition_timer - dt).max(0.0);
        self.shake_timer = (self.shake_timer - dt).max(0.0);
        for particle in &mut self.particles {
            particle.life -= dt;
            particle.x += particle.vx * dt;
            particle.y += particle.vy * dt;
            particle.vy += 6.0 * dt;
        }
        self.particles.retain(|particle| particle.life > 0.0);
        if !self.is_dead && !self.level_complete {
            self.level_time += dt;
        }

        if self.is_dead {
            self.death_timer -= dt;
            if self.death_timer <= 0.0 {
                if self.lives <= 0 {
                    self.save.high_score = self.save.high_score.max(self.score);
                    self.persist_save();
                    self.screen = Screen::GameOver;
                } else if restart_pressed {
                    self.reset();
                }
            }
            return;
        }

        if self.level_complete {
            if restart_pressed {
                if self.endless || self.current_level < self.config.max_level {
                    self.current_level += 1;
                    self.reset();
                } else {
                    self.won = true;
                    self.screen = Screen::Victory;
                }
            }
            return;
        }

        if self.start_timer > 0.0 {
            self.start_timer -= dt;
            return;
        }

        // Update timers
        self.player.coyote_timer -= dt;
        self.player.jump_buffer_timer -= dt;

        // Key states from config
        let left_pressed = keys
            .iter()
            .any(|&k| self.config.key_matches(k, &self.config.keys.left));
        let right_pressed = keys
            .iter()
            .any(|&k| self.config.key_matches(k, &self.config.keys.right));
        let jump_pressed = keys
            .iter()
            .any(|&k| self.config.key_matches(k, &self.config.keys.jump));

        // Horizontal movement
        let mut target_vx = 0.0;
        let mut moving = false;
        if left_pressed {
            target_vx -= self.config.physics.target_vx;
            moving = true;
        }
        if right_pressed {
            target_vx += self.config.physics.target_vx;
            moving = true;
        }

        // Acceleration/Friction
        if moving {
            let accel = if self.player.on_ground {
                self.config.physics.accel_ground
            } else {
                self.config.physics.accel_air
            };
            if target_vx > 0.0 {
                self.facing = 1;
            } else if target_vx < 0.0 {
                self.facing = -1;
            }
            if self.player.vx < target_vx {
                self.player.vx = (self.player.vx + accel * dt).min(target_vx);
            } else if self.player.vx > target_vx {
                self.player.vx = (self.player.vx - accel * dt).max(target_vx);
            }
        } else {
            let friction = if self.player.on_ground {
                self.config.physics.friction
            } else {
                self.config.physics.friction * 0.5
            };
            if self.player.vx > 0.0 {
                self.player.vx = (self.player.vx - friction * dt).max(0.0);
            } else if self.player.vx < 0.0 {
                self.player.vx = (self.player.vx + friction * dt).min(0.0);
            }
        }

        // Jump input and buffering: only on the press edge, so holding
        // jump does not auto-jump on every landing.
        let jump_newly_pressed = newly_pressed
            .iter()
            .any(|&k| self.config.key_matches(k, &self.config.keys.jump));
        if jump_newly_pressed {
            self.player.jump_buffer_timer = self.config.physics.jump_buffer_time;
        }

        // Jump logic (Coyote time and Buffer)
        if self.player.jump_buffer_timer > 0.0 && self.player.coyote_timer > 0.0 {
            self.player.vy = self.config.physics.jump_vy;
            self.player.on_ground = false;
            self.player.coyote_timer = 0.0;
            self.player.jump_buffer_timer = 0.0;
        }

        // Substep physics so a long frame (dt is capped at 0.05s) cannot
        // move Dave more than a fraction of a tile per step. Without this,
        // a fast fall tunnels through one-tile platforms and hazards.
        const MAX_STEP: f32 = 1.0 / 240.0;
        let steps = (dt / MAX_STEP).ceil().max(1.0) as u32;
        let step_dt = dt / steps as f32;
        for _ in 0..steps {
            self.step_physics(step_dt, jump_pressed);
            if self.is_dead || self.level_complete {
                break;
            }
        }
    }

    /// One physics substep: gravity, movement, collision and tile interaction.
    fn step_physics(&mut self, dt: f32, jump_pressed: bool) {
        // Gravity with variable jump height
        let gravity = if self.player.vy < 0.0 && !jump_pressed {
            self.config.physics.gravity * self.config.physics.jump_release_gravity_mult
        } else {
            self.config.physics.gravity
        };
        self.player.vy += gravity * dt;

        // Vertical movement and collision
        let next_y = self.player.y + self.player.vy * dt;
        if self.is_colliding(self.player.x, next_y) {
            if self.player.vy > 0.0 {
                self.player.on_ground = true;
                self.player.coyote_timer = self.config.physics.coyote_time;
                self.player.y = next_y.floor() - 0.01;
            } else {
                self.player.y = next_y.floor() + 1.0;
            }
            self.player.vy = 0.0;
        } else {
            self.player.y = next_y;
            // Robust on-ground check: are we standing on a wall?
            if self.is_colliding(self.player.x, self.player.y + 0.1) {
                self.player.on_ground = true;
                self.player.coyote_timer = self.config.physics.coyote_time;
            } else {
                self.player.on_ground = false;
            }
        }

        // Horizontal movement and collision
        let next_x = self.player.x + self.player.vx * dt;
        if self.is_colliding(next_x, self.player.y) {
            self.player.vx = 0.0;
            if next_x > self.player.x {
                self.player.x = next_x.floor() - 0.01;
            } else {
                self.player.x = next_x.floor() + 1.0;
            }
        } else {
            self.player.x = next_x;
        }

        // Interaction
        let tx = self.player.x.floor() as usize;
        let ty = self.player.y.floor() as usize;

        if tx < LEVEL_WIDTH && ty < LEVEL_HEIGHT {
            match self.level[ty][tx] {
                Tile::Trophy => {
                    self.player.has_trophy = true;
                    self.level[ty][tx] = Tile::Empty;
                    self.score += 500;
                    self.pending_bell = true;
                    let color = theme_for_level(self.current_level).trophy;
                    self.spawn_particles(tx as f32, ty as f32, "✦", color, 10);
                    self.message = format!(
                        "Got the Trophy! +500 points. Now reach the Exit ({})!",
                        if self.use_ascii { "][" } else { "E" }
                    );
                }
                Tile::Diamond => {
                    self.score += 100;
                    self.pending_bell = true;
                    let color = theme_for_level(self.current_level).diamond;
                    self.spawn_particles(tx as f32, ty as f32, "✧", color, 6);
                    self.level[ty][tx] = Tile::Empty;
                    self.message = "Collected a Diamond! +100 points".to_string();
                }
                Tile::Exit => {
                    if self.player.has_trophy {
                        self.level_complete = true;
                        self.score += 1000;
                        self.pending_bell = true;
                        let color = theme_for_level(self.current_level).exit;
                        self.spawn_particles(tx as f32, ty as f32, "✦", color, 14);
                        let new_best = self.save.record_completion(
                            self.current_level,
                            self.level_time,
                            self.score,
                        );
                        self.persist_save();
                        let _ = new_best;
                        if self.endless || self.current_level < self.config.max_level {
                            self.message =
                                "Level Complete! +1000 points. Press ENTER for next level."
                                    .to_string();
                        } else {
                            self.message = "All Levels Complete! +1000 points. Press ENTER to win!"
                                .to_string();
                        }
                    } else {
                        self.message = format!(
                            "You need the Trophy ({}) first!",
                            if self.use_ascii { "★" } else { "*" }
                        );
                    }
                }
                Tile::Hazard => {
                    self.is_dead = true;
                    self.pending_bell = true;
                    self.shake_timer = 0.25;
                    let color = theme_for_level(self.current_level).hazard;
                    self.spawn_particles(tx as f32, ty as f32, "✕", color, 8);
                    self.death_timer = 0.5;
                    self.lives -= 1;
                    if self.lives > 0 {
                        self.message = format!(
                            "Ouch! You hit a hazard! Lives left: {}. Press ENTER to restart.",
                            self.lives
                        );
                    } else {
                        self.message =
                            "GAME OVER! You ran out of lives. Press ENTER to restart game."
                                .to_string();
                    }
                }
                _ => {}
            }
        }
    }

    /// Checks if a given coordinate (x, y) collides with a wall.
    fn is_colliding(&self, x: f32, y: f32) -> bool {
        let tx = x.floor() as i32;
        let ty = y.floor() as i32;
        if tx < 0 || tx >= LEVEL_WIDTH as i32 || ty < 0 || ty >= LEVEL_HEIGHT as i32 {
            return true;
        }
        self.level[ty as usize][tx as usize] == Tile::Wall
    }

    fn cell(&self, text: &str, color: Option<PaletteColor>) -> Cell {
        Cell {
            text: text.to_string(),
            fg: if self.config.accessibility.color {
                color
            } else {
                None
            },
            bg: None,
        }
    }

    fn bg_cell(&self, text: &str, fg: Option<PaletteColor>, bg: PaletteColor) -> Cell {
        Cell {
            text: text.to_string(),
            fg: if self.config.accessibility.color {
                fg
            } else {
                None
            },
            bg: if self.config.accessibility.color {
                Some(bg)
            } else {
                None
            },
        }
    }

    /// Dave's glyph(s) for the current animation state.
    fn dave_glyph(&self) -> &'static str {
        let anim = self.config.accessibility.animations;
        if self.is_dead {
            return if self.use_ascii { "✕ " } else { "✕" };
        }
        let airborne = !self.player.on_ground;
        let running = self.player.vx.abs() > 0.5;
        if self.use_ascii {
            if airborne {
                if self.player.vy < 0.0 {
                    "☺↑"
                } else {
                    "☺↓"
                }
            } else if running && anim {
                match (self.frame / 6) % 2 {
                    0 => "☺/",
                    _ => "☺\\",
                }
            } else if anim && (self.frame / 90).is_multiple_of(20) {
                "- " // blink
            } else {
                "☺ "
            }
        } else if airborne {
            if self.facing < 0 { "◐" } else { "◑" }
        } else if running && anim && (self.frame / 6) % 2 == 1 {
            "d"
        } else {
            "D"
        }
    }

    fn build_frame(&self) -> Frame {
        let theme = theme_for_level(self.current_level);
        let width = LEVEL_WIDTH * if self.use_ascii { 2 } else { 1 };
        let blank = |game: &Game| vec![game.cell(" ", None); width];
        if self.screen != Screen::Playing {
            return self.build_screen_frame(width);
        }
        let mut frame: Frame = Vec::new();
        // Header
        let mut header = blank(self);
        let title = format!(
            "--- RUSTY DAVE - Level {} ({}) ---",
            self.current_level, theme.name
        );
        for (i, ch) in title.chars().enumerate() {
            if i < width {
                header[i] = self.cell(&ch.to_string(), Some(theme.accent));
            }
        }
        frame.push(header);
        // Level
        for y in 0..LEVEL_HEIGHT {
            let mut row: Vec<Cell> = Vec::with_capacity(width);
            for x in 0..LEVEL_WIDTH {
                let is_dave =
                    x == self.player.x.floor() as usize && y == self.player.y.floor() as usize;
                if is_dave {
                    let glyph = self.dave_glyph();
                    let color = if self.is_dead {
                        theme.hazard
                    } else {
                        theme.dave
                    };
                    for ch in glyph.chars() {
                        row.push(self.bg_cell(&ch.to_string(), Some(color), theme.background));
                    }
                    if !self.use_ascii && glyph.chars().count() == 0 {
                        row.push(self.cell(" ", None));
                    }
                    continue;
                }
                let top_surface = y == 0 || self.level[y - 1][x] != Tile::Wall;
                let (glyph, color): (&str, Option<PaletteColor>) = match self.level[y][x] {
                    Tile::Empty => {
                        // Deterministic stars/sparkles plus a silhouette
                        // ridge near the bottom, parallax-shifted by Dave.
                        let shift = if self.config.accessibility.animations {
                            (self.player.x / 4.0) as usize
                        } else {
                            0
                        };
                        let hash = ((x + shift) as u32).wrapping_mul(2654435761)
                            ^ (y as u32).wrapping_mul(40503)
                            ^ self.current_level.wrapping_mul(97);
                        let ridge = LEVEL_HEIGHT - 2 - ((x + shift * 2) % 7 == 0) as usize;
                        if y == ridge && (x + shift) % 3 != 0 {
                            (
                                if self.use_ascii { "▓▓" } else { "▓" },
                                Some(theme.silhouette),
                            )
                        } else if hash.is_multiple_of(29) {
                            (if self.use_ascii { "· " } else { "·" }, Some(theme.accent))
                        } else if hash.is_multiple_of(61) {
                            (
                                if self.use_ascii { "✦ " } else { "✦" },
                                Some(theme.silhouette),
                            )
                        } else {
                            (if self.use_ascii { "  " } else { " " }, None)
                        }
                    }
                    Tile::Wall => {
                        if top_surface {
                            (
                                if self.use_ascii { "▀▀" } else { "▀" },
                                Some(theme.wall_top),
                            )
                        } else {
                            (if self.use_ascii { "██" } else { "█" }, Some(theme.wall))
                        }
                    }
                    Tile::Trophy => {
                        let g = if self.use_ascii {
                            "★ "
                        } else if self.config.accessibility.animations && (self.frame / 30) % 2 == 1
                        {
                            "✦"
                        } else {
                            "★"
                        };
                        (g, Some(theme.trophy))
                    }
                    Tile::Exit => (if self.use_ascii { "][" } else { "▣" }, Some(theme.exit)),
                    Tile::Hazard => (if self.use_ascii { "▲▲" } else { "▲" }, Some(theme.hazard)),
                    Tile::Diamond => {
                        let g = if self.use_ascii {
                            "♦ "
                        } else if self.config.accessibility.animations && (self.frame / 20) % 2 == 1
                        {
                            "✧"
                        } else {
                            "♦"
                        };
                        (g, Some(theme.diamond))
                    }
                };
                for ch in glyph.chars() {
                    row.push(self.bg_cell(&ch.to_string(), color, theme.background));
                }
            }
            row.truncate(width);
            while row.len() < width {
                row.push(self.cell(" ", None));
            }
            frame.push(row);
        }
        // Particle overlay (visual only).
        if self.config.accessibility.animations {
            for particle in &self.particles {
                let px = particle.x.floor() as i32;
                let py = particle.y.floor() as i32;
                if px >= 0 && py >= 0 && (px as usize) < LEVEL_WIDTH && (py as usize) < LEVEL_HEIGHT
                {
                    let cell_x = px as usize * if self.use_ascii { 2 } else { 1 };
                    if let Some(row) = frame.get_mut(py as usize + 1)
                        && cell_x < row.len()
                    {
                        row[cell_x] =
                            self.bg_cell(particle.glyph, Some(particle.color), theme.background);
                    }
                }
            }
        }
        // Level-start wipe transition.
        if self.config.accessibility.animations && self.transition_timer > 0.0 {
            let reveal = ((0.4 - self.transition_timer) / 0.4 * width as f32) as usize;
            for row in frame.iter_mut().skip(1) {
                for cell in row.iter_mut().skip(reveal) {
                    *cell = self.bg_cell(" ", None, theme.background);
                }
            }
        }
        // Screen shake on death: shift level rows by one cell.
        if self.config.accessibility.animations && self.shake_timer > 0.0 {
            let dir = if (self.frame / 2).is_multiple_of(2) {
                1
            } else {
                -1
            };
            for row in frame.iter_mut().skip(1).take(LEVEL_HEIGHT) {
                if dir > 0 {
                    row.rotate_right(1);
                } else {
                    row.rotate_left(1);
                }
            }
        }
        // Message + HUD
        for text in [
            self.message.clone(),
            format!(
                "Score: {:06} | Lives: {} | Trophy: {} | Time: {:.1}s{}",
                self.score,
                "♥".repeat(self.lives.max(0) as usize),
                if self.player.has_trophy { "YES" } else { "NO" },
                self.level_time,
                self.save
                    .best_times
                    .get(&self.current_level.to_string())
                    .map(|best| format!(" | Best: {best:.1}s"))
                    .unwrap_or_default()
            ),
        ] {
            let mut row = blank(self);
            let color = if self.is_dead {
                Some(theme.hazard)
            } else if self.level_complete {
                Some(theme.exit)
            } else {
                None
            };
            for (i, ch) in text.chars().enumerate() {
                if i < width {
                    row[i] = self.cell(&ch.to_string(), color);
                }
            }
            frame.push(row);
        }
        frame
    }

    fn build_screen_frame(&self, width: usize) -> Frame {
        let theme = theme_for_level(self.current_level);
        let lines: Vec<String> = match self.screen {
            Screen::Title => vec![
                "██████╗ ██╗   ██╗███████╗████████╗██╗   ██╗".to_string(),
                "██╔══██╗██║   ██║██╔════╝╚══██╔══╝╚██╗ ██╔╝".to_string(),
                "██████╔╝██║   ██║███████╗   ██║    ╚████╔╝ ".to_string(),
                "██╔══██╗██║   ██║╚════██║   ██║     ╚██╔╝  ".to_string(),
                "██║  ██║╚██████╔╝███████║   ██║      ██║   ".to_string(),
                "╚═╝  ╚═╝ ╚═════╝ ╚══════╝   ╚═╝      ╚═╝   ".to_string(),
                "D A V E".to_string(),
                String::new(),
                "Collect the trophy, then reach the exit.".to_string(),
                "Diamonds +100 | Trophy +500 | Level +1000".to_string(),
                String::new(),
                format!(
                    "Level {} ({})  |  High score: {}",
                    self.current_level, theme.name, self.save.high_score
                ),
                if self.save.unlocked_level > 1 {
                    format!(
                        "Unlocked up to level {} (use --continue)",
                        self.save.unlocked_level
                    )
                } else {
                    String::new()
                },
                String::new(),
                "Move: Left/Right or A/D   Jump: Up/W/Space".to_string(),
                "Pause: P   Quit: Esc/Q".to_string(),
                String::new(),
                "Press ENTER to play".to_string(),
            ],
            Screen::Paused => vec![
                "PAUSED".to_string(),
                String::new(),
                format!(
                    "Level {}  |  Score: {}  |  Time: {:.1}s",
                    self.current_level, self.score, self.level_time
                ),
                String::new(),
                "Press P or ENTER to resume, Esc/Q to quit".to_string(),
            ],
            Screen::GameOver => vec![
                "GAME OVER".to_string(),
                String::new(),
                format!(
                    "Score: {}  |  High score: {}",
                    self.score, self.save.high_score
                ),
                format!("Reached level {}", self.current_level),
                String::new(),
                "Press ENTER to play again, Esc/Q to quit".to_string(),
            ],
            Screen::Victory => vec![
                "CONGRATULATIONS!".to_string(),
                String::new(),
                "You escaped with the trophy!".to_string(),
                format!(
                    "Final score: {}  |  High score: {}",
                    self.score, self.save.high_score
                ),
                String::new(),
                "Press ENTER to play again, Esc/Q to quit".to_string(),
            ],
            Screen::Playing => Vec::new(),
        };
        let mut frame: Frame = Vec::new();
        for _ in 0..4 {
            frame.push(vec![self.cell(" ", None); width]);
        }
        for line in &lines {
            let mut row = vec![self.cell(" ", None); width];
            let pad = width.saturating_sub(line.chars().count()) / 2;
            for (i, ch) in line.chars().enumerate() {
                if pad + i < width {
                    row[pad + i] = self.cell(&ch.to_string(), Some(theme.accent));
                }
            }
            frame.push(row);
        }
        while frame.len() < LEVEL_HEIGHT + 3 {
            frame.push(vec![self.cell(" ", None); width]);
        }
        frame
    }

    /// Renders the current frame, emitting only cells that changed since
    /// the previous frame (no full-screen clear, so no flicker).
    fn draw(&mut self, stdout: &mut io::Stdout) -> io::Result<()> {
        let frame = self.build_frame();
        let mut out = String::new();
        for (y, row) in frame.iter().enumerate() {
            let mut x = 0;
            while x < row.len() {
                let changed = self
                    .prev_frame
                    .as_ref()
                    .and_then(|prev| prev.get(y))
                    .and_then(|prev_row| prev_row.get(x))
                    .map(|prev_cell| prev_cell != &row[x])
                    .unwrap_or(true);
                if !changed {
                    x += 1;
                    continue;
                }
                out.push_str(&format!("\x1b[{};{}H", y + 1, x + 1));
                let mut last_style: Option<(Option<PaletteColor>, Option<PaletteColor>)> = None;
                while x < row.len() {
                    let cell = &row[x];
                    let cell_changed = self
                        .prev_frame
                        .as_ref()
                        .and_then(|prev| prev.get(y))
                        .and_then(|prev_row| prev_row.get(x))
                        .map(|prev_cell| prev_cell != cell)
                        .unwrap_or(true);
                    if !cell_changed {
                        break;
                    }
                    let style = (cell.fg, cell.bg);
                    if last_style != Some(style) {
                        out.push_str(&style_escape(cell.fg, cell.bg, self.truecolor));
                        last_style = Some(style);
                    }
                    out.push_str(&cell.text);
                    x += 1;
                }
            }
        }
        out.push_str("\x1b[0m");
        queue!(stdout, Print(out))?;
        stdout.flush()?;
        self.prev_frame = Some(frame);
        Ok(())
    }
}

/// One terminal cell in a rendered frame.
#[derive(Debug, Clone, PartialEq)]
struct Cell {
    text: String,
    fg: Option<PaletteColor>,
    bg: Option<PaletteColor>,
}

type Frame = Vec<Vec<Cell>>;

fn style_escape(fg: Option<PaletteColor>, bg: Option<PaletteColor>, truecolor: bool) -> String {
    let mut s = String::from("\x1b[0m");
    if let Some(c) = fg {
        if truecolor {
            s.push_str(&format!("\x1b[38;2;{};{};{}m", c.rgb.0, c.rgb.1, c.rgb.2));
        } else {
            s.push_str(&format!("\x1b[{}m", c.ansi));
        }
    }
    if let Some(c) = bg {
        if truecolor {
            s.push_str(&format!("\x1b[48;2;{};{};{}m", c.rgb.0, c.rgb.1, c.rgb.2));
        } else {
            s.push_str(&format!("\x1b[{}m", c.ansi + 10));
        }
    }
    s
}

/// Number of cells that differ between two frames (renderer test helper).
#[cfg(test)]
fn count_changed(prev: &Frame, next: &Frame) -> usize {
    let mut n = 0;
    for (y, row) in next.iter().enumerate() {
        for (x, cell) in row.iter().enumerate() {
            if prev.get(y).and_then(|r| r.get(x)) != Some(cell) {
                n += 1;
            }
        }
    }
    n
}

/// Restores the terminal when dropped, including on error or panic paths
/// that unwind through `main`. Without this, a failure after entering raw
/// mode / the alternate screen leaves the user's terminal broken.
struct TerminalGuard;

impl TerminalGuard {
    fn setup(stdout: &mut io::Stdout) -> io::Result<Self> {
        enable_raw_mode()?;
        // From here on, failures must still restore the terminal, so create
        // the guard before doing anything else that can fail.
        let guard = TerminalGuard;
        execute!(
            stdout,
            EnterAlternateScreen,
            cursor::Hide,
            Clear(ClearType::All),
        )?;
        // Keyboard enhancement gives exact key-release events where the
        // terminal supports it; ignore failure on legacy terminals.
        let _ = execute!(
            stdout,
            PushKeyboardEnhancementFlags(KeyboardEnhancementFlags::REPORT_EVENT_TYPES)
        );
        Ok(guard)
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let mut stdout = io::stdout();
        let _ = execute!(stdout, PopKeyboardEnhancementFlags);
        let _ = execute!(stdout, cursor::Show, LeaveAlternateScreen);
        let _ = disable_raw_mode();
    }
}

/// Minimum terminal size (columns, rows) needed to render the game.
fn required_size(use_ascii: bool) -> (u16, u16) {
    let width = LEVEL_WIDTH as u16 * if use_ascii { 2 } else { 1 };
    // Title row + level + message row + score row.
    let height = LEVEL_HEIGHT as u16 + 3;
    (width, height)
}

fn terminal_fits(size: (u16, u16), use_ascii: bool) -> bool {
    let (width, height) = required_size(use_ascii);
    size.0 >= width && size.1 >= height
}

fn draw_too_small(stdout: &mut io::Stdout, size: (u16, u16), use_ascii: bool) -> io::Result<()> {
    let (width, height) = required_size(use_ascii);
    queue!(
        stdout,
        cursor::MoveTo(0, 0),
        Clear(ClearType::All),
        Print(format!(
            "Terminal too small: Rusty Dave needs at least {width}x{height}, yours is {}x{}.\r\nResize the terminal to keep playing (Esc/Q to quit).",
            size.0, size.1
        ))
    )?;
    stdout.flush()
}

/// What the command line asked us to do.
#[derive(Debug, PartialEq)]
enum CliAction {
    Run {
        level: Option<u32>,
        seed: Option<u32>,
        daily: bool,
        endless: bool,
        use_ascii: bool,
        continue_game: bool,
        no_color: bool,
        no_animations: bool,
        sound: bool,
    },
    Help,
    Version,
}

const USAGE: &str = "Rusty Dave - a terminal platformer

USAGE:
    rustydave [LEVEL] [--ascii] [--endless]
    rustydave --seed SEED [--endless]
    rustydave --daily [--endless]

ARGS:
    LEVEL       Start at this level (clamped to max_level in config.toml)

OPTIONS:
    --seed SEED Play the procedurally generated level for SEED (shareable)
    --daily     Play today's daily level (same seed for everyone, UTC)
    --endless   Keep generating levels past the campaign instead of winning
    --continue  Start at your highest unlocked level
    --no-color  Disable colours (monochrome/accessibility)
    --no-animations
                Disable collectible animations
    --sound     Terminal-bell sounds on events
    --ascii     Use 2-character ASCII graphics (needs a 120-column terminal)
    -h, --help  Print this help and exit
    -V, --version
                Print version and exit

CONTROLS (default, rebindable in config.toml):
    Left/Right or A/D   Move
    Up, W or Space      Jump
    Enter               Restart / next level
    Esc or Q            Quit

Collect the trophy, then reach the exit. Diamonds are worth 100 points,
the trophy 500, and finishing a level 1000. Hazards cost a life.";

fn parse_args(args: &[String]) -> Result<CliAction, String> {
    let mut level: Option<u32> = None;
    let mut seed: Option<u32> = None;
    let mut daily = false;
    let mut endless = false;
    let mut use_ascii = false;
    let mut continue_game = false;
    let mut no_color = false;
    let mut no_animations = false;
    let mut sound = false;
    let mut iter = args.iter().skip(1);
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--ascii" => use_ascii = true,
            "--daily" => daily = true,
            "--endless" => endless = true,
            "--continue" => continue_game = true,
            "--no-color" => no_color = true,
            "--no-animations" => no_animations = true,
            "--sound" => sound = true,
            "--seed" => {
                let value = iter
                    .next()
                    .ok_or_else(|| "--seed needs a numeric value".to_string())?;
                seed = Some(
                    value
                        .parse::<u32>()
                        .map_err(|_| format!("invalid seed '{value}'"))?,
                );
            }
            "-h" | "--help" => return Ok(CliAction::Help),
            "-V" | "--version" => return Ok(CliAction::Version),
            _ => match arg.parse::<u32>() {
                Ok(parsed) => {
                    if level.is_some() {
                        return Err(format!("unexpected extra argument '{arg}'"));
                    }
                    level = Some(parsed);
                }
                Err(_) => return Err(format!("unknown argument '{arg}'")),
            },
        }
    }
    if level.is_some() && (seed.is_some() || daily) {
        return Err("LEVEL cannot be combined with --seed or --daily".to_string());
    }
    if seed.is_some() && daily {
        return Err("--seed and --daily cannot be combined".to_string());
    }
    Ok(CliAction::Run {
        level,
        seed,
        daily,
        endless,
        use_ascii,
        continue_game,
        no_color,
        no_animations,
        sound,
    })
}

/// Entry point for the Rusty Dave game.
/// Sets up the terminal, runs the game loop, and cleans up on exit.
fn main() -> io::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let (
        requested_level,
        seed,
        daily,
        endless,
        use_ascii,
        continue_game,
        no_color,
        no_animations,
        sound,
    ) = match parse_args(&args) {
        Ok(CliAction::Run {
            level,
            seed,
            daily,
            endless,
            use_ascii,
            continue_game,
            no_color,
            no_animations,
            sound,
        }) => (
            level,
            seed,
            daily,
            endless,
            use_ascii,
            continue_game,
            no_color,
            no_animations,
            sound,
        ),
        Ok(CliAction::Help) => {
            println!("{USAGE}");
            return Ok(());
        }
        Ok(CliAction::Version) => {
            println!("rustydave {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        Err(message) => {
            eprintln!("Error: {message}\n\n{USAGE}");
            std::process::exit(2);
        }
    };
    let config = match Config::load() {
        Ok(config) => config,
        Err(message) => {
            eprintln!("Error: {message}");
            std::process::exit(2);
        }
    };
    let mut config = config;
    if no_color {
        config.accessibility.color = false;
    }
    if no_animations {
        config.accessibility.animations = false;
    }
    if sound {
        config.accessibility.sound = true;
    }
    let save_path = SaveData::default_path();
    let save = save_path
        .as_deref()
        .map(SaveData::load_from)
        .unwrap_or_default();
    let start_level = if continue_game && seed.is_none() && !daily {
        save.unlocked_level.clamp(1, config.max_level.max(1))
    } else if daily {
        let days = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() / 86_400)
            .unwrap_or(0);
        let seed = daily_seed(days);
        if !endless {
            config.max_level = seed;
        }
        seed
    } else if let Some(seed) = seed {
        if !endless {
            config.max_level = seed.max(1);
        }
        seed.max(1)
    } else {
        requested_level
            .unwrap_or(1)
            .clamp(1, config.max_level.max(1))
    };

    let mut stdout = io::stdout();
    let guard = TerminalGuard::setup(&mut stdout)?;
    let mut term_size = terminal::size().unwrap_or((0, 0));

    let mut game = Game::new_with_mode(start_level, config, use_ascii, endless);
    game.save = save;
    game.save_path = save_path;
    let mut last_tick = Instant::now();
    let release_events = supports_keyboard_enhancement().unwrap_or(false);
    let mut input = InputState::new(release_events);

    while game.running {
        let now = Instant::now();
        let dt = now.duration_since(last_tick).as_secs_f32().min(0.05);
        last_tick = now;

        while event::poll(Duration::from_millis(0))? {
            match event::read()? {
                Event::Resize(width, height) => {
                    term_size = (width, height);
                    game.prev_frame = None;
                    queue!(stdout, Clear(ClearType::All))?;
                }
                Event::Key(key_event) => {
                    let ctrl_c = key_event.modifiers.contains(KeyModifiers::CONTROL)
                        && matches!(key_event.code, KeyCode::Char('c') | KeyCode::Char('C'));
                    match key_event.kind {
                        KeyEventKind::Press => {
                            input.press(key_event.code, Instant::now(), false);
                            if ctrl_c
                                || game
                                    .config
                                    .key_matches(key_event.code, &game.config.keys.quit)
                            {
                                game.running = false;
                            }
                        }
                        KeyEventKind::Repeat => {
                            input.press(key_event.code, Instant::now(), true);
                        }
                        KeyEventKind::Release => {
                            input.release(key_event.code);
                        }
                    }
                }
                _ => {}
            }
        }

        if !terminal_fits(term_size, use_ascii) {
            game.prev_frame = None;
            draw_too_small(&mut stdout, term_size, use_ascii)?;
            std::thread::sleep(Duration::from_millis(50));
            continue;
        }

        let held = input.held_keys(Instant::now());
        let newly_pressed = input.take_newly_pressed();
        game.update(dt, &held, &newly_pressed);
        if game.pending_bell {
            game.pending_bell = false;
            if game.config.accessibility.sound {
                print!("\x07");
                let _ = stdout.flush();
            }
        }
        game.draw(&mut stdout)?;

        let elapsed = now.elapsed();
        if elapsed < Duration::from_millis(16) {
            std::thread::sleep(Duration::from_millis(16) - elapsed);
        }
    }

    drop(guard);

    if game.won {
        println!(
            "CONGRATULATIONS! You escaped with the trophy! Final score: {}",
            game.score
        );
    } else if game.lives <= 0 {
        println!("GAME OVER! Final score: {}", game.score);
    } else {
        println!(
            "Thanks for playing! Score: {} (reached level {})",
            game.score, game.current_level
        );
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_game_init_level() {
        let game = Game::new(3, Config::default(), false);
        assert_eq!(game.current_level, 3);
        assert!(game.message.contains("Level 3"));
    }

    #[test]
    fn test_game_init_level_clamping() {
        // We don't clamp in Game::new, we clamp in main (via parse_args).
        // But let's check Game::new handles whatever it's given.
        let game = Game::new(10, Config::default(), false);
        assert_eq!(game.current_level, 10);
    }

    #[test]
    fn test_parse_args() {
        let run = |level, use_ascii| {
            Ok(CliAction::Run {
                level,
                seed: None,
                daily: false,
                endless: false,
                use_ascii,
                continue_game: false,
                no_color: false,
                no_animations: false,
                sound: false,
            })
        };
        assert_eq!(parse_args(&["exe".to_string()]), run(None, false));
        assert_eq!(
            parse_args(&["exe".to_string(), "3".to_string()]),
            run(Some(3), false)
        );
        assert_eq!(
            parse_args(&["exe".to_string(), "--ascii".to_string()]),
            run(None, true)
        );
        assert_eq!(
            parse_args(&["exe".to_string(), "5".to_string(), "--ascii".to_string()]),
            run(Some(5), true)
        );
        assert_eq!(
            parse_args(&["exe".to_string(), "--help".to_string()]),
            Ok(CliAction::Help)
        );
        assert_eq!(
            parse_args(&["exe".to_string(), "-V".to_string()]),
            Ok(CliAction::Version)
        );
        assert!(parse_args(&["exe".to_string(), "--bogus".to_string()]).is_err());
        assert_eq!(
            parse_args(&["exe".to_string(), "--seed".to_string(), "42".to_string()]),
            Ok(CliAction::Run {
                level: None,
                seed: Some(42),
                daily: false,
                endless: false,
                use_ascii: false,
                continue_game: false,
                no_color: false,
                no_animations: false,
                sound: false
            })
        );
        assert!(parse_args(&["exe".to_string(), "--seed".to_string()]).is_err());
        assert!(parse_args(&["exe".to_string(), "3".to_string(), "--daily".to_string()]).is_err());
        assert!(parse_args(&["exe".to_string(), "1".to_string(), "2".to_string()]).is_err());
    }

    #[test]
    fn test_config_default() {
        let config = Config::default();
        assert_eq!(config.physics.gravity, 80.0);
        assert!(config.keys.left.contains(&"Left".to_string()));
    }

    #[test]
    fn test_key_matches() {
        let config = Config::default();
        assert!(config.key_matches(KeyCode::Left, &config.keys.left));
        assert!(config.key_matches(KeyCode::Char('a'), &config.keys.left));
        assert!(config.key_matches(KeyCode::Char('A'), &config.keys.left));
        assert!(!config.key_matches(KeyCode::Right, &config.keys.left));
    }

    #[test]
    fn test_diamond_collection() {
        let mut game = Game::new(1, Config::default(), false);
        game.start_timer = 0.0;
        game.score = 0;
        game.level[10][10] = Tile::Diamond;
        game.player.x = 10.0;
        game.player.y = 10.0;

        // Mock a small update to trigger interaction
        let keys = HashSet::new();
        game.update(0.01, &keys, &HashSet::new());

        assert_eq!(game.score, 100);
        assert_eq!(game.level[10][10], Tile::Empty);
    }

    #[test]
    fn test_lives_decrement() {
        let mut game = Game::new(1, Config::default(), false);
        game.start_timer = 0.0;
        game.lives = 3;
        game.level[10][10] = Tile::Hazard;
        game.player.x = 10.0;
        game.player.y = 10.0;

        let keys = HashSet::new();
        game.update(0.01, &keys, &HashSet::new());

        assert_eq!(game.lives, 2);
        assert!(game.is_dead);
    }

    #[test]
    fn test_input_expires_without_release_events() {
        let mut input = InputState::new(false);
        let t0 = Instant::now();
        input.press(KeyCode::Left, t0, false);
        assert!(input.held_keys(t0).contains(&KeyCode::Left));
        // No release event ever arrives; the key must not stick forever.
        let later = t0 + InputState::EXPIRY + Duration::from_millis(1);
        assert!(!input.held_keys(later).contains(&KeyCode::Left));
    }

    #[test]
    fn test_input_release_events_are_exact() {
        let mut input = InputState::new(true);
        let t0 = Instant::now();
        input.press(KeyCode::Left, t0, false);
        let much_later = t0 + Duration::from_secs(10);
        assert!(input.held_keys(much_later).contains(&KeyCode::Left));
        input.release(KeyCode::Left);
        assert!(!input.held_keys(much_later).contains(&KeyCode::Left));
    }

    #[test]
    fn test_input_newly_pressed_only_on_first_press() {
        let mut input = InputState::new(true);
        let t0 = Instant::now();
        input.press(KeyCode::Char(' '), t0, false);
        input.press(KeyCode::Char(' '), t0, true); // OS repeat while held
        assert_eq!(input.take_newly_pressed().len(), 1);
        assert!(input.take_newly_pressed().is_empty());
    }

    #[test]
    fn test_required_terminal_size() {
        assert_eq!(required_size(false), (60, 23));
        assert_eq!(required_size(true), (120, 23));
        assert!(terminal_fits((80, 24), false));
        assert!(!terminal_fits((80, 24), true));
        assert!(!terminal_fits((120, 22), true));
        assert!(terminal_fits((120, 23), true));
    }

    fn empty_level_game() -> Game {
        let mut game = Game::new(1, Config::default(), false);
        game.start_timer = 0.0;
        game.level = [[Tile::Empty; LEVEL_WIDTH]; LEVEL_HEIGHT];
        game
    }

    #[test]
    fn test_fast_fall_does_not_tunnel_through_platform() {
        let mut game = empty_level_game();
        game.level[15].fill(Tile::Wall);
        game.player.x = 10.0;
        game.player.y = 12.0;
        game.player.vy = 200.0; // far above terminal velocity
        // One long frame: previously Dave moved ~2.5 tiles and could skip
        // straight through the one-tile platform.
        game.update(0.05, &HashSet::new(), &HashSet::new());
        assert!(
            game.player.y < 15.0,
            "Dave tunnelled to y={}",
            game.player.y
        );
        assert!(game.player.on_ground);
    }

    #[test]
    fn test_fast_fall_does_not_skip_hazard() {
        let mut game = empty_level_game();
        game.level[15].fill(Tile::Wall);
        game.level[14][10] = Tile::Hazard;
        game.player.x = 10.0;
        game.player.y = 12.0;
        game.player.vy = 200.0;
        game.update(0.05, &HashSet::new(), &HashSet::new());
        assert!(game.is_dead, "hazard interaction was skipped");
    }

    #[test]
    fn test_terminal_velocity_caps_fall_speed() {
        let mut game = empty_level_game();
        game.player.x = 10.0;
        game.player.y = 2.0;
        game.player.vy = 0.0;
        for _ in 0..120 {
            game.update(1.0 / 60.0, &HashSet::new(), &HashSet::new());
            assert!(game.player.vy <= game.config.physics.max_fall_speed);
            if game.player.y > 17.0 {
                break;
            }
        }
    }

    #[test]
    fn test_endless_mode_advances_past_max_level() {
        let mut game = Game::new_with_mode(10, Config::default(), false, true);
        game.screen = Screen::Playing;
        game.level_complete = true;
        let enter: HashSet<KeyCode> = [KeyCode::Enter].into_iter().collect();
        game.update(0.01, &HashSet::new(), &enter);
        assert_eq!(game.current_level, 11);
        assert!(!game.won);
    }

    #[test]
    fn test_title_pause_and_game_over_screens() {
        let enter: HashSet<KeyCode> = [KeyCode::Enter].into_iter().collect();
        let pause: HashSet<KeyCode> = [KeyCode::Char('p')].into_iter().collect();
        let mut game = Game::new_with_mode(1, Config::default(), false, false);
        assert_eq!(game.screen, Screen::Title);
        game.update(0.01, &HashSet::new(), &enter);
        assert_eq!(game.screen, Screen::Playing);
        game.update(0.01, &HashSet::new(), &pause);
        assert_eq!(game.screen, Screen::Paused);
        game.update(0.01, &HashSet::new(), &pause);
        assert_eq!(game.screen, Screen::Playing);
        // Death with no lives left goes to the game-over screen.
        game.lives = 0;
        game.is_dead = true;
        game.death_timer = 0.0;
        game.update(0.01, &HashSet::new(), &HashSet::new());
        assert_eq!(game.screen, Screen::GameOver);
        game.update(0.01, &HashSet::new(), &enter);
        assert_eq!(game.screen, Screen::Playing);
        assert_eq!(game.lives, 3);
    }

    #[test]
    fn test_diff_renderer_only_changed_cells() {
        let mut game = Game::new(1, Config::default(), false);
        let frame1 = game.build_frame();
        let frame2 = game.build_frame();
        assert_eq!(count_changed(&frame1, &frame2), 0);
        game.score += 100;
        let frame3 = game.build_frame();
        let changed = count_changed(&frame1, &frame3);
        assert!(changed > 0 && changed < 20, "changed={changed}");
        // Header shows the theme name.
        let header: String = frame1[0].iter().map(|c| c.text.as_str()).collect();
        assert!(header.contains("Cave"), "{header}");
    }

    #[test]
    fn test_dave_sprite_states() {
        let mut game = Game::new(1, Config::default(), false);
        game.player.on_ground = true;
        game.player.vx = 0.0;
        assert_eq!(game.dave_glyph(), "D");
        game.player.on_ground = false;
        game.facing = 1;
        assert_eq!(game.dave_glyph(), "◑");
        game.facing = -1;
        assert_eq!(game.dave_glyph(), "◐");
        game.is_dead = true;
        assert_eq!(game.dave_glyph(), "✕");
    }

    #[test]
    fn test_particles_spawn_and_expire() {
        let mut game = Game::new(1, Config::default(), false);
        let color = theme_for_level(1).diamond;
        game.spawn_particles(5.0, 5.0, "✧", color, 6);
        assert_eq!(game.particles.len(), 6);
        game.update(0.6, &HashSet::new(), &HashSet::new());
        assert!(game.particles.is_empty());
        // No particles when animations are disabled.
        game.config.accessibility.animations = false;
        game.spawn_particles(5.0, 5.0, "✧", color, 6);
        assert!(game.particles.is_empty());
    }
}
