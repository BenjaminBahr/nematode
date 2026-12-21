use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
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

#[derive(Debug, Serialize, Deserialize)]
struct ConfigFile {
    config: Config,
}

impl Config {
    pub fn new() -> Self {
        // Try to load from default.config, fall back to hardcoded defaults
        let config_path = Path::new("default.config");
        if config_path.exists() {
            let config_str = fs::read_to_string(config_path).expect("Failed to read default.config");
            let config_file: ConfigFile =
                toml::from_str(&config_str).expect("Failed to parse default.config");
            config_file.config
        } else {
            // Hardcoded defaults
            let config_file = ConfigFile {
                config: Config {
                    x_min: 0.0,
                    x_max: 1600.0,
                    y_min: 0.0,
                    y_max: 1080.0,
                    q_food_base: 100.0,
                    q_food_range: 50.0,
                    p_food_spawn: 0.001,
                    d_food: 0.8,
                    d_scent_min: 5.0,
                },
            };
            // Save defaults to default.config
            let config_str = toml::to_string(&config_file).expect("Failed to serialize config");
            fs::write(config_path, config_str).expect("Failed to write default.config");
            config_file.config
        }
    }
}
