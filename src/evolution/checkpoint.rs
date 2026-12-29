use std::fmt;
use std::fs;
use std::path::Path;

use ndarray::{Array1, Array2};
use serde::{Deserialize, Serialize};

use crate::brain::Brain;
use crate::config::BrainConfig;
use crate::nematode::SENSOR_COUNT;

/// A saved genome with the context and result of the run that produced it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Checkpoint {
    pub run_index: u64,
    pub run_seed: u64,
    pub generation: u64,
    pub world_seed: u64,
    pub age: u64,
    pub energy_gained: f32,
    pub final_energy: f32,
    pub distance: f32,
    pub moving_ticks: u64,
    pub alive: bool,
    pub n_neurons: usize,
    pub h_max: f32,
    pub weights: Vec<Vec<f32>>,
    pub bias: Vec<f32>,
}

#[derive(Debug)]
pub enum CheckpointError {
    Io(std::io::Error),
    Parse(toml::de::Error),
    Shape(String),
}

impl Checkpoint {
    pub fn load(path: &Path) -> Result<Self, CheckpointError> {
        let text = fs::read_to_string(path)?;
        Ok(toml::from_str(&text)?)
    }

    /// Validate the stored shape and build a brain with a silent state.
    pub fn into_brain(self) -> Result<Brain, CheckpointError> {
        let n = self.n_neurons;
        let rows = n + 2;
        let cols = n + SENSOR_COUNT;

        if self.weights.len() != rows {
            return Err(CheckpointError::Shape(format!(
                "expected {rows} weight rows, got {}",
                self.weights.len()
            )));
        }
        for (index, row) in self.weights.iter().enumerate() {
            if row.len() != cols {
                return Err(CheckpointError::Shape(format!(
                    "weight row {index} has {} values, expected {cols}",
                    row.len()
                )));
            }
        }
        if self.bias.len() != rows {
            return Err(CheckpointError::Shape(format!(
                "expected {rows} biases, got {}",
                self.bias.len()
            )));
        }

        let flat: Vec<f32> = self.weights.into_iter().flatten().collect();
        let weights = Array2::from_shape_vec((rows, cols), flat)
            .map_err(|error| CheckpointError::Shape(error.to_string()))?;

        Ok(Brain {
            config: BrainConfig {
                n_neurons: n,
                h_max: self.h_max,
            },
            weights,
            bias: Array1::from_vec(self.bias),
            state: Array1::zeros(n),
        })
    }
}

impl fmt::Display for CheckpointError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CheckpointError::Io(error) => write!(f, "checkpoint file I/O failed: {error}"),
            CheckpointError::Parse(error) => write!(f, "failed to parse checkpoint: {error}"),
            CheckpointError::Shape(message) => write!(f, "invalid checkpoint shape: {message}"),
        }
    }
}

impl std::error::Error for CheckpointError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            CheckpointError::Io(error) => Some(error),
            CheckpointError::Parse(error) => Some(error),
            CheckpointError::Shape(_) => None,
        }
    }
}

impl From<std::io::Error> for CheckpointError {
    fn from(error: std::io::Error) -> Self {
        CheckpointError::Io(error)
    }
}

impl From<toml::de::Error> for CheckpointError {
    fn from(error: toml::de::Error) -> Self {
        CheckpointError::Parse(error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn checkpoint(n_neurons: usize, weights: Vec<Vec<f32>>, bias: Vec<f32>) -> Checkpoint {
        Checkpoint {
            run_index: 0,
            run_seed: 1,
            generation: 2,
            world_seed: 3,
            age: 4,
            energy_gained: 5.0,
            final_energy: 6.0,
            distance: 7.0,
            moving_ticks: 8,
            alive: true,
            n_neurons,
            h_max: 0.5,
            weights,
            bias,
        }
    }

    #[test]
    fn into_brain_preserves_the_genome() {
        // given a one-neuron checkpoint with known weights and biases
        let weights = vec![vec![0.1; 8], vec![0.2; 8], vec![0.3; 8]];
        let bias = vec![0.4, 0.5, 0.6];

        // when
        let brain = checkpoint(1, weights, bias)
            .into_brain()
            .expect("valid checkpoint");

        // then
        assert_eq!(brain.config.n_neurons, 1);
        assert_eq!(brain.config.h_max, 0.5);
        assert_eq!(brain.weights.shape(), &[3, 8]);
        assert_eq!(brain.weights[[0, 0]], 0.1);
        assert_eq!(brain.bias[2], 0.6);
        assert!(brain.state.iter().all(|value| *value == 0.0));
    }

    #[test]
    fn into_brain_rejects_a_wrong_shape() {
        // given a checkpoint with one weight row missing
        let checkpoint = checkpoint(1, vec![vec![0.0; 8]; 2], vec![0.0; 3]);

        // when
        let result = checkpoint.into_brain();

        // then
        assert!(
            matches!(&result, Err(CheckpointError::Shape(_))),
            "{result:?}"
        );
    }
}
