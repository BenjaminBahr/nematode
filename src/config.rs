use serde::{Deserialize, Serialize};
use std::fmt;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorldConfig {
    pub x_min: f32,
    pub x_max: f32,
    pub y_min: f32,
    pub y_max: f32,
    pub q_food_base: f32,
    pub q_food_range: f32,
    pub p_food_spawn: f32,
    pub d_food: f32,
    pub d_scent_min: f32,
}

impl Default for WorldConfig {
    fn default() -> Self {
        WorldConfig {
            x_min: 0.0,
            x_max: 1600.0,
            y_min: 0.0,
            y_max: 1080.0,
            q_food_base: 100.0,
            q_food_range: 50.0,
            p_food_spawn: 0.001,
            d_food: 0.8,
            d_scent_min: 5.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NematodeConfig {
    pub r_eat: f32,
    pub q_eat_rate: f32,
    pub e_start: f32,
    pub e_max: f32,
    pub e_basal: f32,
    pub c_speed: f32,
    pub d_speed: f32,
    pub v_max: f32,
    pub w_max: f32,
}

impl Default for NematodeConfig {
    fn default() -> Self {
        NematodeConfig {
            r_eat: 5.0,
            q_eat_rate: 20.0,
            e_start: 500.0,
            e_max: 1000.0,
            e_basal: 0.1,
            c_speed: 0.05,
            d_speed: 1.5,
            v_max: 4.0,
            w_max: 0.1,
        }
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct ConfigFile {
    pub world: WorldConfig,
    pub nematode: NematodeConfig,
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
