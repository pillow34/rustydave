// Grid coordinates are clearer as index loops in this codebase.
#![allow(clippy::needless_range_loop)]

use rustydave::{Config, LEVEL_HEIGHT, LEVEL_WIDTH, Tile, generate_level, validate_level};

fn main() {
    let config = match Config::load() {
        Ok(config) => config,
        Err(message) => {
            eprintln!("Error: {message}");
            std::process::exit(2);
        }
    };
    // Optional seed range: validate_levels [START] [END]
    // Defaults to the campaign, 1..=max_level.
    let args: Vec<String> = std::env::args().collect();
    let start: u32 = args.get(1).and_then(|a| a.parse().ok()).unwrap_or(1);
    let end: u32 = args
        .get(2)
        .and_then(|a| a.parse().ok())
        .unwrap_or(config.max_level);
    let mut failures = 0;
    let total_levels = end.saturating_sub(start) + 1;
    for seed in start..=end {
        let (level, (px, py)) = generate_level(seed);
        let mut seed_failed = false;

        // 1. Basic Existence Checks
        let mut trophy_pos = None;
        let mut exit_pos = None;

        for y in 0..LEVEL_HEIGHT {
            for x in 0..LEVEL_WIDTH {
                if level[y][x] == Tile::Trophy {
                    trophy_pos = Some((x, y));
                    if y + 1 >= LEVEL_HEIGHT || level[y + 1][x] != Tile::Wall {
                        println!(
                            "Seed {}: Trophy at ({}, {}) has no platform below!",
                            seed, x, y
                        );
                        seed_failed = true;
                    }
                }
                if level[y][x] == Tile::Exit {
                    exit_pos = Some((x, y));
                    if y + 1 >= LEVEL_HEIGHT || level[y + 1][x] != Tile::Wall {
                        println!(
                            "Seed {}: Exit at ({}, {}) has no platform below!",
                            seed, x, y
                        );
                        seed_failed = true;
                    }
                }
            }
        }

        if trophy_pos.is_none() {
            println!("Seed {}: No Trophy found!", seed);
            seed_failed = true;
        }
        if exit_pos.is_none() {
            println!("Seed {}: No Exit found!", seed);
            seed_failed = true;
        }

        // 2. Player Start Safety
        let p_tx = px.floor() as usize;
        let p_ty = py.floor() as usize;
        if p_tx >= LEVEL_WIDTH
            || p_ty >= LEVEL_HEIGHT
            || level[p_ty][p_tx] == Tile::Wall
            || level[p_ty][p_tx] == Tile::Hazard
        {
            println!(
                "Seed {}: Player starts in dangerous location ({}, {})",
                seed, px, py
            );
            seed_failed = true;
        }

        // 3. Hazard Rule Checks
        // Rules:
        // - Single or double hazards only (max 2 consecutive)
        // - Separated by at least 3 blocks
        // - Not more than 4 hazards in any 15-block horizontal range
        for y in 0..LEVEL_HEIGHT {
            let mut x = 0;
            while x < LEVEL_WIDTH {
                if level[y][x] == Tile::Hazard {
                    let mut count = 0;
                    while x < LEVEL_WIDTH && level[y][x] == Tile::Hazard {
                        count += 1;
                        x += 1;
                    }
                    if count > 2 {
                        println!(
                            "Seed {}: Too many consecutive hazards at y={}! Found {}",
                            seed, y, count
                        );
                        seed_failed = true;
                    }

                    // Separation check: peek ahead for next hazard
                    let mut space = 0;
                    let sep_start = x;
                    while x < LEVEL_WIDTH && level[y][x] != Tile::Hazard {
                        space += 1;
                        x += 1;
                    }
                    if x < LEVEL_WIDTH && level[y][x] == Tile::Hazard && space < 3 {
                        println!(
                            "Seed {}: Hazards too close together at y={}! Space was only {} blocks",
                            seed, y, space
                        );
                        seed_failed = true;
                    }
                    // Backtrack to just after the hazard block to continue scanning from there
                    x = sep_start;
                } else {
                    x += 1;
                }
            }

            // Density check: sliding window of 15 tiles
            for start_x in 0..=(LEVEL_WIDTH as i32 - 15).max(0) as usize {
                let mut hazard_count = 0;
                for i in 0..15 {
                    if start_x + i < LEVEL_WIDTH && level[y][start_x + i] == Tile::Hazard {
                        hazard_count += 1;
                    }
                }
                if hazard_count > 4 {
                    println!(
                        "Seed {}: Hazard density too high at y={}, x range {}..{}",
                        seed,
                        y,
                        start_x,
                        start_x + 15
                    );
                    seed_failed = true;
                    break;
                }
            }
        }

        // 4. Boundary Check
        for x in 0..LEVEL_WIDTH {
            if level[0][x] != Tile::Wall {
                println!("Seed {}: Top boundary broken at x={}", seed, x);
                seed_failed = true;
            }
            if level[LEVEL_HEIGHT - 1][x] != Tile::Wall
                && level[LEVEL_HEIGHT - 1][x] != Tile::Hazard
            {
                println!("Seed {}: Bottom boundary broken at x={}", seed, x);
                seed_failed = true;
            }
        }
        for y in 0..LEVEL_HEIGHT {
            if level[y][0] != Tile::Wall {
                println!("Seed {}: Left boundary broken at y={}", seed, y);
                seed_failed = true;
            }
            if level[y][LEVEL_WIDTH - 1] != Tile::Wall {
                println!("Seed {}: Right boundary broken at y={}", seed, y);
                seed_failed = true;
            }
        }

        // 5. Physics-based solvability: simulated jump/fall trajectories
        // using the game's actual physics, trophy first, then exit.
        let report = validate_level(&level, (px, py), &config);
        if !report.trophy_reachable {
            println!("Seed {seed}: Trophy is NOT reachable from start!");
            seed_failed = true;
        } else if !report.exit_reachable {
            println!("Seed {seed}: Exit is NOT reachable after the Trophy!");
            seed_failed = true;
        }

        if seed_failed {
            failures += 1;
        }
    }

    if failures == 0 {
        println!("All {total_levels} levels (seeds {start}..={end}) validated successfully!");
    } else {
        println!("Found {} seeds with validation failures.", failures);
        std::process::exit(1);
    }
}
