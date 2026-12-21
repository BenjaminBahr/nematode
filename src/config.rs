use serde::{Deserialize, Serialize};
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

#[derive(Debug, Serialize, Deserialize)]
pub struct ConfigFile {
    pub world: WorldConfig,
    pub nematode: NematodeConfig,
}

impl ConfigFile {
    /// Load `default.config`, or write it from the built-in defaults if it
    /// does not exist yet.
    pub fn load() -> Self {
        let config_path = Path::new("default.config");
        if config_path.exists() {
            let config_str =
                fs::read_to_string(config_path).expect("Failed to read default.config");
            toml::from_str(&config_str).expect("Failed to parse default.config")
        } else {
            let config_file = ConfigFile {
                world: WorldConfig {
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
                nematode: NematodeConfig {
                    r_eat: 5.0,
                    q_eat_rate: 20.0,
                    e_start: 500.0,
                    e_max: 1000.0,
                    e_basal: 0.1,
                    c_speed: 0.05,
                    d_speed: 1.5,
                    v_max: 4.0,
                    w_max: 0.1,
                },
            };
            let config_str = toml::to_string(&config_file).expect("Failed to serialize config");
            fs::write(config_path, config_str).expect("Failed to write default.config");
            config_file
        }
    }
}
