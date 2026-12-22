mod brain;
mod config;
mod environment;
mod evolution;
mod nematode;
mod simulation;

use std::time::Instant;

use crate::config::ConfigFile;
use crate::evolution::{Evolution, GenerationReport, Recorder};

fn main() {
    let config = ConfigFile::load();
    let mut evolution = Evolution::new(&config);
    let mut recorder = Recorder::new(&config.evolution.log_path, &config)
        .expect("failed to open the evolution log");

    loop {
        let start = Instant::now();
        let report = evolution.step();
        print_generation(&report, start.elapsed().as_secs_f64());

        let periodic = config.evolution.record_every > 0
            && report.generation % config.evolution.record_every == 0;
        if periodic || report.new_best {
            recorder
                .write_generation(&report)
                .expect("failed to write the evolution log");
        }
        if report.new_best {
            let brain = evolution.best_brain().expect("new best without a brain");
            recorder
                .write_genome(brain, &report)
                .expect("failed to write the genome checkpoint");
        }
    }
}

fn print_generation(report: &GenerationReport, seconds: f64) {
    let cap = if report.max_age == report.max_ticks {
        " (cap)"
    } else {
        ""
    };
    let at_cap = 100.0 * report.at_cap as f64 / report.population as f64;
    let best_gained = report
        .top
        .first()
        .map(|run| run.energy_gained)
        .unwrap_or(0.0);
    let new_best = if report.new_best { "  [new best]" } else { "" };

    println!(
        "gen {} (world {}): max {}{}, mean {:.0}, at cap {}/{} ({:.1}%), best gained {:.1}, {:.1}s{}",
        report.generation,
        report.world_seed,
        report.max_age,
        cap,
        report.mean_age,
        report.at_cap,
        report.population,
        at_cap,
        best_gained,
        seconds,
        new_best
    );
}
