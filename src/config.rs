use serde::{Deserialize, Serialize};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorldConfig {
    pub x_min: f32,
    pub x_max: f32,
    pub y_min: f32,
    pub y_max: f32,
    /// Number of persistent regions for each chemical.
    pub n_regions_a: usize,
    pub n_regions_b: usize,
    /// Radius shared by all chemical regions.
    pub region_radius: f32,
    /// Strength of each region in its chemical's direction field.
    pub scent_strength: f32,
    pub d_scent_min: f32,
    /// Inclusive bounds for the random number of ticks between value flips.
    pub flip_interval_min: u64,
    pub flip_interval_max: u64,
}

impl Default for WorldConfig {
    fn default() -> Self {
        WorldConfig {
            x_min: 0.0,
            x_max: 400.0,
            y_min: 0.0,
            y_max: 400.0,
            n_regions_a: 5,
            n_regions_b: 5,
            region_radius: 5.0,
            scent_strength: 100.0,
            d_scent_min: 5.0,
            flip_interval_min: 1000,
            flip_interval_max: 2500,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NematodeConfig {
    /// Signed nourishing chemical energy per tick.
    pub q_eat_rate: f32,
    /// Signed depleting chemical energy per tick; normally negative.
    pub q_deplete_rate: f32,
    pub e_start: f32,
    pub e_max: f32,
    pub e_basal: f32,
    pub c_speed: f32,
    pub d_speed: f32,
    pub v_max: f32,
    pub w_max: f32,
    pub s_scent: f32,
}

impl Default for NematodeConfig {
    fn default() -> Self {
        NematodeConfig {
            q_eat_rate: 20.0,
            q_deplete_rate: -40.0,
            e_start: 100.0,
            e_max: 1000.0,
            e_basal: 0.1,
            c_speed: 0.05,
            d_speed: 1.5,
            v_max: 4.0,
            w_max: 0.1,
            s_scent: 0.5,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BrainConfig {
    pub n_neurons: usize,
    pub h_max: f32,
}

impl Default for BrainConfig {
    fn default() -> Self {
        BrainConfig {
            n_neurons: 20,
            h_max: 0.5,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SimulationConfig {
    pub w_init: f32,
    pub max_ticks: u64,
    pub seed: u64,
}

impl Default for SimulationConfig {
    fn default() -> Self {
        SimulationConfig {
            w_init: 0.5,
            max_ticks: 10000,
            seed: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EvolutionConfig {
    pub population: usize,
    pub n_elite: usize,
    pub n_fresh: usize,
    pub w_mut: f32,
    pub threads: usize,
    pub record_every: u64,
    pub record_top: usize,
    pub log_path: PathBuf,
}

impl Default for EvolutionConfig {
    fn default() -> Self {
        EvolutionConfig {
            population: 10_000,
            n_elite: 10,
            n_fresh: 1_000,
            w_mut: 0.02,
            threads: 0,
            record_every: 3,
            record_top: 10,
            log_path: PathBuf::from("records/evolution.log"),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConfigFile {
    pub world: WorldConfig,
    pub nematode: NematodeConfig,
    pub brain: BrainConfig,
    pub simulation: SimulationConfig,
    pub evolution: EvolutionConfig,
}

#[derive(Debug)]
pub enum ConfigError {
    Io(std::io::Error),
    Parse(toml::de::Error),
    Serialize(toml::ser::Error),
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConfigError::Io(e) => write!(f, "config file I/O failed: {e}"),
            ConfigError::Parse(e) => write!(f, "failed to parse config: {e}"),
            ConfigError::Serialize(e) => write!(f, "failed to serialize config: {e}"),
        }
    }
}

impl std::error::Error for ConfigError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            ConfigError::Io(e) => Some(e),
            ConfigError::Parse(e) => Some(e),
            ConfigError::Serialize(e) => Some(e),
        }
    }
}

impl From<std::io::Error> for ConfigError {
    fn from(e: std::io::Error) -> Self {
        ConfigError::Io(e)
    }
}

impl From<toml::de::Error> for ConfigError {
    fn from(e: toml::de::Error) -> Self {
        ConfigError::Parse(e)
    }
}

impl From<toml::ser::Error> for ConfigError {
    fn from(e: toml::ser::Error) -> Self {
        ConfigError::Serialize(e)
    }
}

impl ConfigFile {
    /// Load `default.config`, or write it from the built-in defaults if it
    /// does not exist yet.
    pub fn load() -> Self {
        let path = Path::new("default.config");
        Self::load_from(path).unwrap_or_else(|e| panic!("Failed to load {}: {e}", path.display()))
    }

    /// Same as [`ConfigFile::load`], but for an explicit path.
    pub fn load_from(path: &Path) -> Result<Self, ConfigError> {
        if path.exists() {
            let config_str = fs::read_to_string(path)?;
            Ok(toml::from_str(&config_str)?)
        } else {
            let config_file = ConfigFile::default();
            fs::write(path, toml::to_string(&config_file)?)?;
            Ok(config_file)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn temp_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "nematode_config_{}_{name}.toml",
            std::process::id()
        ))
    }

    fn shipped_path() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("default.config")
    }

    #[test]
    fn shipped_config_parses() {
        // given
        let path = shipped_path();

        // when
        let config = ConfigFile::load_from(&path);

        // then
        assert!(
            config.is_ok(),
            "shipped config must parse: {:?}",
            config.err()
        );
    }

    #[test]
    fn writes_defaults_when_missing() {
        // given
        let path = temp_path("missing");
        let _ = fs::remove_file(&path);

        // when
        let _ = ConfigFile::load_from(&path).expect("creates the file");

        // then
        assert!(path.exists());
        let written = ConfigFile::load_from(&path).expect("written file parses");
        assert_eq!(written.world.x_max, WorldConfig::default().x_max);
        assert_eq!(written.nematode.v_max, NematodeConfig::default().v_max);

        fs::remove_file(&path).expect("cleans up");
    }

    #[test]
    fn reads_existing_file() {
        // given
        let path = temp_path("existing");
        let mut config = ConfigFile::default();
        config.world.region_radius = 7.5;
        config.nematode.q_deplete_rate = -7.0;
        fs::write(&path, toml::to_string(&config).expect("serializes")).expect("writes");

        // when
        let loaded = ConfigFile::load_from(&path).expect("parses");

        // then
        assert_eq!(loaded.world.region_radius, 7.5);
        assert_eq!(loaded.nematode.q_deplete_rate, -7.0);
        fs::remove_file(&path).expect("cleans up");
    }

    #[test]
    fn missing_section_is_a_parse_error() {
        // given
        let path = temp_path("missing_section");
        fs::write(&path, "[world]\nx_min = 0.0\n").expect("writes");

        // when
        let err = ConfigFile::load_from(&path).unwrap_err();

        // then
        assert!(matches!(err, ConfigError::Parse(_)), "unexpected: {err}");
        fs::remove_file(&path).expect("cleans up");
    }

    #[test]
    fn unknown_key_is_rejected() {
        // given
        let text = toml::to_string(&ConfigFile::default()).expect("serializes");
        let text = text.replacen("[world]\n", "[world]\nd_fod = 1.0\n", 1);

        // when
        let result = toml::from_str::<ConfigFile>(&text);

        // then
        assert!(result.is_err());
    }
}
