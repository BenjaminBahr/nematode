use serde::{Deserialize, Serialize};
use std::fmt;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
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
#[serde(deny_unknown_fields)]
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
    pub s_scent: f32,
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
            s_scent: 5.0,
        }
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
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
        let config = ConfigFile::load_from(&shipped_path()).expect("default.config must parse");

        assert_eq!(config.world.x_max, 1600.0);
        assert_eq!(config.world.y_max, 1080.0);
        assert_eq!(config.world.d_food, 0.8);
        assert_eq!(config.world.d_scent_min, config.nematode.r_eat);
        assert_eq!(config.nematode.d_speed, 1.5);
        assert_eq!(config.nematode.e_max, 1000.0);
    }

    #[test]
    fn round_trips_through_toml() {
        let mut config = ConfigFile::default();
        config.world.p_food_spawn = 0.25;
        config.nematode.d_speed = 2.0;

        let text = toml::to_string(&config).expect("serializes");
        let back: ConfigFile = toml::from_str(&text).expect("parses");

        assert_eq!(back.world.p_food_spawn, 0.25);
        assert_eq!(back.nematode.d_speed, 2.0);
        assert_eq!(back.world.x_min, config.world.x_min);
        assert_eq!(back.nematode.r_eat, config.nematode.r_eat);
    }

    #[test]
    fn writes_defaults_when_missing() {
        let path = temp_path("missing");
        let _ = fs::remove_file(&path);

        let config = ConfigFile::load_from(&path).expect("creates the file");

        assert!(path.exists());
        let text = fs::read_to_string(&path).expect("file is readable");
        assert!(text.contains("[world]"));
        assert!(text.contains("[nematode]"));
        assert_eq!(config.world.x_max, WorldConfig::default().x_max);
        assert_eq!(config.nematode.v_max, NematodeConfig::default().v_max);

        fs::remove_file(&path).expect("cleans up");
    }

    #[test]
    fn reads_existing_file() {
        let path = temp_path("existing");
        let mut config = ConfigFile::default();
        config.world.d_food = 0.5;
        fs::write(&path, toml::to_string(&config).expect("serializes")).expect("writes");

        let loaded = ConfigFile::load_from(&path).expect("parses");

        assert_eq!(loaded.world.d_food, 0.5);
        fs::remove_file(&path).expect("cleans up");
    }

    #[test]
    fn missing_section_is_a_parse_error() {
        let path = temp_path("missing_section");
        fs::write(&path, "[world]\nx_min = 0.0\n").expect("writes");

        let err = ConfigFile::load_from(&path).unwrap_err();

        assert!(matches!(err, ConfigError::Parse(_)), "unexpected: {err}");
        fs::remove_file(&path).expect("cleans up");
    }

    #[test]
    fn unknown_key_is_rejected() {
        let text = toml::to_string(&ConfigFile::default()).expect("serializes");
        let text = text.replacen("[world]\n", "[world]\nd_fod = 1.0\n", 1);

        assert!(toml::from_str::<ConfigFile>(&text).is_err());
    }

    #[test]
    fn unreadable_path_is_an_io_error() {
        let path = temp_path("dir");
        fs::create_dir_all(&path).expect("creates dir");

        let err = ConfigFile::load_from(&path).unwrap_err();

        assert!(matches!(err, ConfigError::Io(_)), "unexpected: {err}");
        fs::remove_dir(&path).expect("cleans up");
    }
}
