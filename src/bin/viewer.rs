use std::collections::VecDeque;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use macroquad::prelude::*;
use nematode::brain::Brain;
use nematode::config::ConfigFile;
use nematode::environment::world::Chemical;
use nematode::evolution::Checkpoint;
use nematode::simulation::Simulation;

const PANEL_WIDTH: f32 = 300.0;
const MARGIN: f32 = 20.0;
const SPEEDS: [f32; 5] = [0.25, 0.5, 1.0, 2.0, 5.0];
const DEFAULT_SPEED_INDEX: usize = 2;
const TRAIL_LEN: usize = 1200;

struct Args {
    config: PathBuf,
    genome: Option<PathBuf>,
    seed: Option<u64>,
}

struct ViewInfo {
    checkpoint_name: String,
    run_index: u64,
    generation: u64,
    checkpoint_seed: u64,
    champion_age: u64,
    champion_gained: f32,
}

fn main() {
    let args = match parse_args() {
        Ok(args) => args,
        Err(error) => {
            eprintln!("viewer: {error}");
            eprintln!("{}", usage());
            return;
        }
    };

    let config = match ConfigFile::load_from(&args.config) {
        Ok(config) => config,
        Err(error) => {
            eprintln!("viewer: {error}");
            return;
        }
    };

    let genome_path = match args.genome {
        Some(path) => path,
        None => match newest_checkpoint(&config) {
            Ok(path) => path,
            Err(error) => {
                eprintln!("viewer: {error}");
                return;
            }
        },
    };

    let checkpoint = match Checkpoint::load(&genome_path) {
        Ok(checkpoint) => checkpoint,
        Err(error) => {
            eprintln!("viewer: {error}");
            return;
        }
    };

    let info = ViewInfo {
        checkpoint_name: genome_path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("checkpoint")
            .to_owned(),
        run_index: checkpoint.run_index,
        generation: checkpoint.generation,
        checkpoint_seed: checkpoint.world_seed,
        champion_age: checkpoint.age,
        champion_gained: checkpoint.energy_gained,
    };
    let seed = args.seed.unwrap_or(info.checkpoint_seed);

    let brain = match checkpoint.into_brain() {
        Ok(brain) => brain,
        Err(error) => {
            eprintln!("viewer: {error}");
            return;
        }
    };

    macroquad::Window::from_config(window_conf(), run(config, brain, seed, info));
}

async fn run(config: ConfigFile, brain: Brain, mut seed: u64, info: ViewInfo) {
    let mut simulation = Simulation::with_brain(&config, brain.clone(), seed);
    let mut ticks = 0u64;
    let mut trail: VecDeque<(f32, f32)> = VecDeque::with_capacity(TRAIL_LEN);
    let mut paused = false;
    let mut speed_index = DEFAULT_SPEED_INDEX;
    let mut accumulator = 0.0f32;
    let mut show_trail = true;

    let base_ticks_per_second =
        ((config.world.x_max - config.world.x_min) / config.nematode.v_max.max(0.001)).max(1.0);

    loop {
        if is_key_pressed(KeyCode::Escape) {
            break;
        }
        if is_key_pressed(KeyCode::Space) {
            paused = !paused;
            accumulator = 0.0;
        }
        if is_key_pressed(KeyCode::R) {
            simulation = Simulation::with_brain(&config, brain.clone(), seed);
            ticks = 0;
            trail.clear();
            accumulator = 0.0;
            paused = false;
        }
        if is_key_pressed(KeyCode::N) {
            seed = seed.wrapping_add(1);
            simulation = Simulation::with_brain(&config, brain.clone(), seed);
            ticks = 0;
            trail.clear();
            accumulator = 0.0;
            paused = false;
        }
        if is_key_pressed(KeyCode::T) {
            show_trail = !show_trail;
        }
        if is_key_pressed(KeyCode::Up) {
            speed_index = (speed_index + 1).min(SPEEDS.len() - 1);
        }
        if is_key_pressed(KeyCode::Down) {
            speed_index = speed_index.saturating_sub(1);
        }
        if is_key_pressed(KeyCode::S) && paused && simulation.nematode.alive {
            advance(&mut simulation, &mut ticks, &mut trail);
        }

        if !paused && simulation.nematode.alive {
            let dt = get_frame_time().min(0.1);
            accumulator += dt * base_ticks_per_second * SPEEDS[speed_index];

            let mut steps = 0;
            while accumulator >= 1.0 && steps < 1000 {
                advance(&mut simulation, &mut ticks, &mut trail);
                accumulator -= 1.0;
                steps += 1;

                if !simulation.nematode.alive {
                    accumulator = 0.0;
                    break;
                }
            }
        } else if !simulation.nematode.alive {
            accumulator = 0.0;
        }

        draw(
            &config,
            &simulation,
            &info,
            seed,
            ticks,
            paused,
            speed_index,
            base_ticks_per_second,
            show_trail,
            &trail,
        );
        next_frame().await;
    }
}

fn advance(simulation: &mut Simulation, ticks: &mut u64, trail: &mut VecDeque<(f32, f32)>) {
    simulation.step();
    *ticks += 1;
    trail.push_back((simulation.nematode.x, simulation.nematode.y));
    if trail.len() > TRAIL_LEN {
        trail.pop_front();
    }
}

#[allow(clippy::too_many_arguments)]
fn draw(
    config: &ConfigFile,
    simulation: &Simulation,
    info: &ViewInfo,
    seed: u64,
    ticks: u64,
    paused: bool,
    speed_index: usize,
    base_ticks_per_second: f32,
    show_trail: bool,
    trail: &VecDeque<(f32, f32)>,
) {
    let background = Color::new(0.045, 0.055, 0.07, 1.0);
    let arena_background = Color::new(0.085, 0.10, 0.12, 1.0);
    let grid_color = Color::new(1.0, 1.0, 1.0, 0.055);
    let panel_background = Color::new(0.065, 0.075, 0.095, 1.0);
    let hud_text = Color::new(0.86, 0.89, 0.93, 1.0);
    let hud_dim = Color::new(0.55, 0.60, 0.67, 1.0);
    let trail_color = Color::new(0.35, 0.65, 1.0, 1.0);
    let warning = Color::new(1.0, 0.42, 0.36, 1.0);
    let paused_color = Color::new(1.0, 0.82, 0.35, 1.0);
    let running_color = Color::new(0.45, 0.88, 0.58, 1.0);

    clear_background(background);

    let screen_w = screen_width();
    let screen_h = screen_height();
    let panel_width = PANEL_WIDTH.min(screen_w * 0.4);
    let arena_side = (screen_h - 2.0 * MARGIN)
        .min(screen_w - panel_width - 2.0 * MARGIN)
        .max(100.0);
    let arena_left = MARGIN;
    let arena_top = (screen_h - arena_side) / 2.0;

    let world_width = (config.world.x_max - config.world.x_min).max(0.001);
    let world_height = (config.world.y_max - config.world.y_min).max(0.001);
    let scale = (arena_side / world_width).min(arena_side / world_height);
    let draw_width = world_width * scale;
    let draw_height = world_height * scale;
    let origin_x = arena_left + (arena_side - draw_width) / 2.0;
    let origin_y = arena_top + (arena_side - draw_height) / 2.0;

    let to_screen = |x: f32, y: f32| {
        vec2(
            origin_x + (x - config.world.x_min) * scale,
            origin_y + (y - config.world.y_min) * scale,
        )
    };

    draw_rectangle(
        origin_x,
        origin_y,
        draw_width,
        draw_height,
        arena_background,
    );
    draw_rectangle_lines(origin_x, origin_y, draw_width, draw_height, 1.0, grid_color);

    let grid_step = 50.0;
    let mut grid_x = config.world.x_min;
    while grid_x <= config.world.x_max {
        let top = to_screen(grid_x, config.world.y_min);
        let bottom = to_screen(grid_x, config.world.y_max);
        draw_line(top.x, top.y, bottom.x, bottom.y, 1.0, grid_color);
        grid_x += grid_step;
    }
    let mut grid_y = config.world.y_min;
    while grid_y <= config.world.y_max {
        let left = to_screen(config.world.x_min, grid_y);
        let right = to_screen(config.world.x_max, grid_y);
        draw_line(left.x, left.y, right.x, right.y, 1.0, grid_color);
        grid_y += grid_step;
    }

    if show_trail {
        let mut previous: Option<Vec2> = None;
        let trail_len = trail.len().max(1) as f32;
        for (index, &(x, y)) in trail.iter().enumerate() {
            let point = to_screen(x, y);
            if let Some(previous_point) = previous {
                let alpha = 0.04 + 0.36 * (index as f32 / trail_len);
                draw_line(
                    previous_point.x,
                    previous_point.y,
                    point.x,
                    point.y,
                    1.0,
                    Color::new(trail_color.r, trail_color.g, trail_color.b, alpha),
                );
            }
            previous = Some(point);
        }
    }

    for region in &simulation.world.regions {
        let point = to_screen(region.x, region.y);
        let radius = region.radius * scale;
        let nourishing = simulation.world.is_nourishing(region.chemical);
        let fill = if nourishing {
            Color::new(0.20, 0.75, 0.35, 0.45)
        } else {
            Color::new(0.85, 0.25, 0.20, 0.45)
        };
        let outline = match region.chemical {
            Chemical::A => Color::new(0.25, 0.55, 1.0, 0.95),
            Chemical::B => Color::new(0.75, 0.35, 0.95, 0.95),
        };

        draw_circle(point.x, point.y, radius, fill);
        draw_circle_lines(point.x, point.y, radius, 1.0, outline);
        draw_text(
            match region.chemical {
                Chemical::A => "A",
                Chemical::B => "B",
            },
            point.x + radius + 2.0,
            point.y - 2.0,
            13.0,
            outline,
        );
    }

    let nematode = &simulation.nematode;
    let point = to_screen(nematode.x, nematode.y);
    let energy_fraction = (nematode.energy / config.nematode.e_max).clamp(0.0, 1.0);
    let body_color = Color::new(
        1.0 - 0.8 * energy_fraction,
        0.2 + 0.8 * energy_fraction,
        0.2,
        1.0,
    );

    draw_circle(point.x, point.y, 5.0, body_color);
    let (sin_heading, cos_heading) = nematode.heading.sin_cos();
    let head = vec2(point.x + cos_heading * 14.0, point.y + sin_heading * 14.0);
    draw_line(point.x, point.y, head.x, head.y, 2.0, WHITE);
    draw_circle(head.x, head.y, 2.0, WHITE);

    if !nematode.alive {
        draw_rectangle(
            origin_x,
            origin_y,
            draw_width,
            draw_height,
            Color::new(0.0, 0.0, 0.0, 0.45),
        );
        draw_text(
            format!("DIED at tick {ticks} - press R to restart"),
            origin_x + 24.0,
            origin_y + 40.0,
            26.0,
            warning,
        );
    }

    let panel_x = screen_w - panel_width;
    draw_rectangle(panel_x, 0.0, panel_width, screen_h, panel_background);
    draw_line(
        panel_x,
        0.0,
        panel_x,
        screen_h,
        1.0,
        Color::new(1.0, 1.0, 1.0, 0.12),
    );

    let x = panel_x + 16.0;
    let mut y = 34.0;
    let line_height = 20.0;

    draw_text("NEMATODE", x, y, 24.0, hud_text);
    y += 28.0;
    draw_text(&info.checkpoint_name, x, y, 14.0, hud_dim);
    y += line_height;
    draw_text(
        &format!("run {} | generation {}", info.run_index, info.generation),
        x,
        y,
        16.0,
        hud_text,
    );
    y += line_height;
    draw_text(
        &format!(
            "champion: age {}, net E {:.0}",
            info.champion_age, info.champion_gained
        ),
        x,
        y,
        14.0,
        hud_dim,
    );
    y += 28.0;

    draw_text(&format!("world seed {seed}"), x, y, 16.0, hud_text);
    y += 24.0;
    draw_text(&format!("tick {ticks}"), x, y, 18.0, hud_text);
    y += 24.0;

    draw_text(
        &format!(
            "energy {:.1} / {:.0}",
            nematode.energy, config.nematode.e_max
        ),
        x,
        y,
        16.0,
        hud_text,
    );
    y += 7.0;
    let bar_width = panel_width - 32.0;
    draw_rectangle(x, y, bar_width, 10.0, Color::new(0.16, 0.18, 0.21, 1.0));
    draw_rectangle(x, y, bar_width * energy_fraction, 10.0, body_color);
    y += 24.0;

    draw_text(
        &format!("speed {:.2} units/tick", nematode.speed),
        x,
        y,
        16.0,
        hud_text,
    );
    y += line_height;
    draw_text(
        &format!("heading {:.2} rad", nematode.heading),
        x,
        y,
        16.0,
        hud_text,
    );
    y += line_height;
    draw_text(
        &format!("regions {}", simulation.world.regions.len()),
        x,
        y,
        16.0,
        hud_text,
    );
    y += line_height;
    draw_text(
        &format!("nourishing {:?}", simulation.world.nourishing),
        x,
        y,
        16.0,
        hud_text,
    );
    y += line_height;
    draw_text(
        &format!("next flip {}", simulation.world.next_flip_tick),
        x,
        y,
        16.0,
        hud_text,
    );
    y += line_height;
    draw_text(
        &format!(
            "time {:.2}x ({:.0} ticks/s)",
            SPEEDS[speed_index],
            base_ticks_per_second * SPEEDS[speed_index]
        ),
        x,
        y,
        16.0,
        hud_text,
    );
    y += 26.0;

    if !nematode.alive {
        draw_text("DIED", x, y, 18.0, warning);
    } else if paused {
        draw_text("PAUSED", x, y, 18.0, paused_color);
    } else {
        draw_text("RUNNING", x, y, 18.0, running_color);
    }

    let mut controls_y = screen_h - 158.0;
    draw_text("SPACE  pause", x, controls_y, 14.0, hud_dim);
    controls_y += 18.0;
    draw_text("S      single step", x, controls_y, 14.0, hud_dim);
    controls_y += 18.0;
    draw_text("R      restart, same seed", x, controls_y, 14.0, hud_dim);
    controls_y += 18.0;
    draw_text("N      restart, new world", x, controls_y, 14.0, hud_dim);
    controls_y += 18.0;
    draw_text("UP/DN  speed", x, controls_y, 14.0, hud_dim);
    controls_y += 18.0;
    draw_text("T      trail", x, controls_y, 14.0, hud_dim);
    controls_y += 18.0;
    draw_text("ESC    quit", x, controls_y, 14.0, hud_dim);
}

fn window_conf() -> Conf {
    Conf {
        window_title: "Nematode viewer".to_owned(),
        window_width: 1000,
        window_height: 720,
        high_dpi: true,
        window_resizable: true,
        ..Default::default()
    }
}

fn parse_args() -> Result<Args, String> {
    let mut args = Args {
        config: PathBuf::from("default.config"),
        genome: None,
        seed: None,
    };

    let mut inputs = std::env::args().skip(1);
    while let Some(argument) = inputs.next() {
        match argument.as_str() {
            "--config" => {
                args.config = PathBuf::from(
                    inputs
                        .next()
                        .ok_or_else(|| "--config needs a path".to_owned())?,
                );
            }
            "--genome" => {
                args.genome = Some(PathBuf::from(
                    inputs
                        .next()
                        .ok_or_else(|| "--genome needs a path".to_owned())?,
                ));
            }
            "--seed" => {
                let value = inputs
                    .next()
                    .ok_or_else(|| "--seed needs a number".to_owned())?;
                args.seed = Some(
                    value
                        .parse()
                        .map_err(|_| format!("invalid seed: {value}"))?,
                );
            }
            "--help" | "-h" => {
                println!("{}", usage());
                std::process::exit(0);
            }
            other if !other.starts_with('-') && args.genome.is_none() => {
                args.genome = Some(PathBuf::from(other));
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }

    Ok(args)
}

fn newest_checkpoint(config: &ConfigFile) -> Result<PathBuf, String> {
    let parent = config
        .evolution
        .log_path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let directory = parent.join("genomes");

    let entries = fs::read_dir(&directory)
        .map_err(|error| format!("cannot read {}: {error}", directory.display()))?;

    let mut newest: Option<(SystemTime, PathBuf)> = None;
    for entry in entries {
        let entry = entry.map_err(|error| error.to_string())?;
        let path = entry.path();
        if path.extension().and_then(|extension| extension.to_str()) != Some("toml") {
            continue;
        }

        let modified = entry
            .metadata()
            .and_then(|metadata| metadata.modified())
            .unwrap_or(UNIX_EPOCH);
        let replace = match &newest {
            None => true,
            Some((time, _)) => modified > *time,
        };
        if replace {
            newest = Some((modified, path));
        }
    }

    newest.map(|(_, path)| path).ok_or_else(|| {
        format!(
            "no genome checkpoints found in {} (run the evolution first or pass --genome)",
            directory.display()
        )
    })
}

fn usage() -> &'static str {
    "usage: viewer [--config PATH] [--genome PATH] [--seed N]"
}
