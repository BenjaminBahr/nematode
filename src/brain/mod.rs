use ndarray::{Array1, Array2, s};
use rand::RngExt;
use rand::rngs::StdRng;

use crate::config::BrainConfig;
use crate::nematode::{SENSOR_COUNT, Sensors};

/// A fully recurrent network that propagates one step per tick.
///
/// `weights` is an `(n + 2) x (n + 7)` matrix mapping
/// `[internal state; sensors]` to `[next internal state; motor outputs]`.
/// Sensor columns are A forward/lateral, B forward/lateral, inside A, inside B,
/// and energy. Internal neurons use hardtanh, outputs are read raw. The outputs
/// see the state from the start of the tick, so signals that travel through
/// internal neurons take at least one extra tick to reach the motors.
///
/// `step` changes only recurrent state. Weights and biases are changed by
/// `mutate` during initialization or generation advance, never during a run.
#[derive(Debug, Clone)]
pub struct Brain {
    pub config: BrainConfig,
    pub weights: Array2<f32>,
    pub bias: Array1<f32>,
    pub state: Array1<f32>,
}

impl Brain {
    /// A silent brain: zero weights, zero biases, zero state.
    pub fn new(config: &BrainConfig) -> Self {
        let n = config.n_neurons;
        Brain {
            config: config.clone(),
            weights: Array2::zeros((n + 2, n + SENSOR_COUNT)),
            bias: Array1::zeros(n + 2),
            state: Array1::zeros(n),
        }
    }

    /// One tick of propagation. Returns `(turn, speed)` before clamping.
    pub fn step(&mut self, sensors: &Sensors) -> (f32, f32) {
        let n = self.config.n_neurons;
        let mut input = Array1::zeros(n + SENSOR_COUNT);
        input.slice_mut(s![..n]).assign(&self.state);
        input[n] = sensors.scent_a_forward;
        input[n + 1] = sensors.scent_a_lateral;
        input[n + 2] = sensors.scent_b_forward;
        input[n + 3] = sensors.scent_b_lateral;
        input[n + 4] = sensors.inside_a;
        input[n + 5] = sensors.inside_b;
        input[n + 6] = sensors.energy;

        let activation = self.weights.dot(&input) + &self.bias;

        let h_max = self.config.h_max;
        for i in 0..n {
            self.state[i] = activation[i].clamp(-h_max, h_max);
        }

        (activation[n], activation[n + 1])
    }
}

/// A copy of `brain` with every weight and bias shifted by an independent
/// uniform offset in `[-w, w]`. The state is not inherited: the child starts
/// from a silent network.
pub fn mutate(brain: &Brain, w: f32, rng: &mut StdRng) -> Brain {
    let mut child = brain.clone();
    child.state.fill(0.0);

    for weight in child.weights.iter_mut() {
        *weight += (rng.random::<f32>() * 2.0 - 1.0) * w;
    }
    for bias in child.bias.iter_mut() {
        *bias += (rng.random::<f32>() * 2.0 - 1.0) * w;
    }

    child
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    fn sensors(energy: f32) -> Sensors {
        Sensors {
            scent_a_forward: 0.0,
            scent_a_lateral: 0.0,
            scent_b_forward: 0.0,
            scent_b_lateral: 0.0,
            inside_a: 0.0,
            inside_b: 0.0,
            energy,
        }
    }

    #[test]
    fn hardtanh_keeps_state_within_h_max() {
        // given a neuron driven far past the bound by its input
        let config = BrainConfig {
            n_neurons: 1,
            h_max: 0.5,
        };
        let mut brain = Brain::new(&config);
        brain.weights[[0, 7]] = 1000.0; // energy -> internal

        // when
        brain.step(&sensors(1.0));

        // then
        assert_eq!(brain.state[0], 0.5);
    }

    #[test]
    fn output_reads_the_state_from_the_start_of_the_tick() {
        // given a neuron that stores the energy sensor and is read by the turn output
        let config = BrainConfig {
            n_neurons: 1,
            h_max: 0.5,
        };
        let mut brain = Brain::new(&config);
        brain.weights[[0, 7]] = 1.0; // energy -> internal
        brain.weights[[1, 0]] = 1.0; // internal -> turn

        // when
        let (first_turn, _) = brain.step(&sensors(0.8));
        let (second_turn, _) = brain.step(&sensors(0.8));

        // then the output the first tick still saw a zero state, the second
        // one saw the 0.5 stored in the first tick
        assert_eq!(first_turn, 0.0);
        assert_eq!(second_turn, 0.5);
    }

    #[test]
    fn mutation_stays_within_w() {
        // given
        let config = BrainConfig::default();
        let parent = Brain::new(&config);
        let mut rng = StdRng::seed_from_u64(1);

        // when
        let child = mutate(&parent, 0.2, &mut rng);

        // then
        assert!(child.weights.iter().all(|weight| weight.abs() <= 0.2));
        assert!(child.bias.iter().all(|bias| bias.abs() <= 0.2));
        assert!(child.weights.iter().any(|weight| *weight != 0.0));
    }

    #[test]
    fn mutation_does_not_inherit_state() {
        // given a parent that is in the middle of thinking
        let config = BrainConfig::default();
        let mut parent = Brain::new(&config);
        parent.state.fill(1.0);
        let mut rng = StdRng::seed_from_u64(1);

        // when
        let child = mutate(&parent, 0.0, &mut rng);

        // then
        assert!(child.state.iter().all(|value| *value == 0.0));
    }
}
