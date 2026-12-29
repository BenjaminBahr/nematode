use std::fs::{self, File, OpenOptions};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};

use crate::brain::Brain;
use crate::config::ConfigFile;

use super::{Checkpoint, GenerationReport};

/// Append-only, human-readable record of an evolutionary run.
pub struct Recorder {
    file: BufWriter<File>,
    run_seed: u64,
    run_index: u64,
    genome_dir: PathBuf,
}

impl Recorder {
    pub fn new(path: &Path, config: &ConfigFile) -> io::Result<Self> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }

        let has_content = fs::metadata(path)
            .map(|metadata| metadata.len() > 0)
            .unwrap_or(false);
        let previous = fs::read_to_string(path).unwrap_or_default();
        let run_index = previous.matches("## run ").count() as u64;
        let file = OpenOptions::new().create(true).append(true).open(path)?;

        let parent = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let mut recorder = Recorder {
            file: BufWriter::new(file),
            run_seed: config.simulation.seed,
            run_index,
            genome_dir: parent.join("genomes"),
        };
        recorder.write_run_header(config, has_content)?;
        Ok(recorder)
    }

    pub fn write_generation(&mut self, report: &GenerationReport) -> io::Result<()> {
        writeln!(
            self.file,
            "## generation {} — world seed {}",
            report.generation, report.world_seed
        )?;
        writeln!(
            self.file,
            "max age {} ({}) · mean {:.0} · at cap {} ({:.1}%) · best net E {:.1}",
            report.max_age,
            if report.max_age == report.max_ticks {
                "cap"
            } else {
                "no cap"
            },
            report.mean_age,
            report.at_cap,
            percentage(report.at_cap as u64, report.population as u64),
            report
                .top
                .first()
                .map(|run| run.energy_gained)
                .unwrap_or(0.0)
        )?;
        writeln!(
            self.file,
            "all-time best: generation {} (world seed {}), age {} ({}), gained {:.1}, final E {:.1}",
            report.best_ever_generation,
            report.best_ever_world_seed,
            report.best_ever.age,
            if report.best_ever.age == report.max_ticks {
                "cap"
            } else {
                "no cap"
            },
            report.best_ever.energy_gained,
            report.best_ever.final_energy
        )?;
        if report.new_best {
            writeln!(
                self.file,
                "genome checkpoint: {}",
                self.genome_path(report).display()
            )?;
        }
        writeln!(self.file)?;

        let best = &report.top[0];
        writeln!(
            self.file,
            "Best: {} at {} ticks; gained {:.1} energy, ended with {:.1}, \
             travelled {:.1} units, moving {:.0}% of ticks.",
            if best.age == report.max_ticks {
                "reached the cap"
            } else {
                "died"
            },
            best.age,
            best.energy_gained,
            best.final_energy,
            best.distance,
            percentage(best.moving_ticks, best.age)
        )?;
        writeln!(self.file)?;

        writeln!(
            self.file,
            "| rank | age | gained | final E | distance | moving | outcome |"
        )?;
        writeln!(
            self.file,
            "|-----:|----:|-------:|--------:|---------:|-------:|---------|"
        )?;
        for (index, run) in report.top.iter().enumerate() {
            writeln!(
                self.file,
                "| {} | {} | {:.1} | {:.1} | {:.1} | {:.0}% | {} |",
                index + 1,
                run.age,
                run.energy_gained,
                run.final_energy,
                run.distance,
                percentage(run.moving_ticks, run.age),
                if run.age == report.max_ticks {
                    "cap"
                } else {
                    "died"
                }
            )?;
        }
        writeln!(self.file)?;
        self.file.flush()
    }

    /// Write the genome of the current all-time best as a TOML checkpoint.
    pub fn write_genome(&mut self, brain: &Brain, report: &GenerationReport) -> io::Result<()> {
        fs::create_dir_all(&self.genome_dir)?;

        let weights = brain.weights.outer_iter().map(|row| row.to_vec()).collect();
        let checkpoint = Checkpoint {
            run_index: self.run_index,
            run_seed: self.run_seed,
            generation: report.best_ever_generation,
            world_seed: report.best_ever_world_seed,
            age: report.best_ever.age,
            energy_gained: report.best_ever.energy_gained,
            final_energy: report.best_ever.final_energy,
            distance: report.best_ever.distance,
            moving_ticks: report.best_ever.moving_ticks,
            alive: report.best_ever.alive,
            n_neurons: brain.config.n_neurons,
            h_max: brain.config.h_max,
            weights,
            bias: brain.bias.to_vec(),
        };
        let text = toml::to_string_pretty(&checkpoint).map_err(io::Error::other)?;
        let header = "\
# Nematode genome checkpoint
# weights rows: internal neurons, turn, speed
# weights columns: internal state, scent_a_forward, scent_a_lateral, scent_b_forward, scent_b_lateral, inside_a, inside_b, energy

";
        fs::write(self.genome_path(report), format!("{header}{text}"))?;
        Ok(())
    }

    fn write_run_header(&mut self, config: &ConfigFile, append: bool) -> io::Result<()> {
        if append {
            writeln!(self.file)?;
            writeln!(self.file, "---")?;
        }
        writeln!(self.file, "# Nematode evolution log")?;
        writeln!(
            self.file,
            "# Selection: age, then net chemical energy gained."
        )?;
        writeln!(
            self.file,
            "# age: ticks survived; gained: signed realized chemical energy change; final E: energy at end;"
        )?;
        writeln!(
            self.file,
            "# distance: actual path length; moving: fraction of ticks with speed > 0."
        )?;
        writeln!(self.file)?;
        writeln!(
            self.file,
            "## run {} — seed {}",
            self.run_index, config.simulation.seed
        )?;
        writeln!(
            self.file,
            "world {:.0}x{:.0}, regions A={}, B={}, radius={}, flip={}..={}",
            config.world.x_max,
            config.world.y_max,
            config.world.n_regions_a,
            config.world.n_regions_b,
            config.world.region_radius,
            config.world.flip_interval_min,
            config.world.flip_interval_max
        )?;
        writeln!(
            self.file,
            "nematode q_eat_rate={}, q_deplete_rate={}, e_start={}, e_basal={}, v_max={}, w_max={}",
            config.nematode.q_eat_rate,
            config.nematode.q_deplete_rate,
            config.nematode.e_start,
            config.nematode.e_basal,
            config.nematode.v_max,
            config.nematode.w_max
        )?;
        writeln!(
            self.file,
            "brain n_neurons={}, h_max={}",
            config.brain.n_neurons, config.brain.h_max
        )?;
        writeln!(
            self.file,
            "evolution population={}, n_elite={}, n_fresh={}, w_init={}, w_mut={}",
            config.evolution.population,
            config.evolution.n_elite,
            config.evolution.n_fresh,
            config.simulation.w_init,
            config.evolution.w_mut
        )?;
        writeln!(self.file, "max_ticks={}", config.simulation.max_ticks)?;
        writeln!(self.file)?;
        self.file.flush()
    }

    fn genome_path(&self, report: &GenerationReport) -> PathBuf {
        self.genome_dir.join(format!(
            "best_run{}_seed{}_gen{:04}.toml",
            self.run_index, self.run_seed, report.best_ever_generation
        ))
    }
}

fn percentage(part: u64, total: u64) -> f64 {
    if total == 0 {
        0.0
    } else {
        100.0 * part as f64 / total as f64
    }
}
