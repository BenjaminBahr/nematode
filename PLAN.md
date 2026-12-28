# Nematode within-lifetime learning experiment

**Date:** 2026-12-28  
**Status:** Design summary and planning baseline; no simulator changes have been implemented.

This document summarizes the repository review and the subsequent design discussion. It is not, by itself, approval to implement every item below. Open contract decisions should be settled explicitly before implementation begins.

## 1. Purpose

The current simulator already evolves competent nematodes by mutating fixed brain genomes between generations. The proposed next direction is to add **within-lifetime learning**: a brain should change during a run in response to experience, rather than relying only on inter-generational mutation.

The immediate goal is not to make the existing food-following behavior slightly more efficient. It is to create a small, measurable experiment in which the worm can:

1. acquire an association between a neutral sensory cue and an experienced consequence;
2. generalize that association to other situations with the same cue;
3. unlearn or reverse the association when the contingency changes; and
4. be compared fairly with a non-plastic control.

## 2. Current repository baseline

At the time of review, the repository was clean on `main` at `98e9c87`.

- `src/environment/` implements a continuous 2D world, random food spawning and decay, and an inverse-square scent field with near-distance saturation.
- `src/nematode/mod.rs` implements position, heading, speed, energy, eating, movement costs, and four sensors: forward scent, lateral scent, nearby food, and normalized energy.
- `src/brain/mod.rs` implements a dense recurrent network with 20 internal neurons by default, bounded internal activation, and raw turn/speed outputs. Weights and biases currently change through evolutionary mutation, not during a run.
- `src/simulation/mod.rs` runs a fixed tick sequence: food decay/spawn, sensing, brain step, movement/clamping, eating, and energy drain. The default run cap is 4000 ticks.
- `src/evolution/` evaluates populations in parallel, ranks by age and then energy gained, breeds elites/mutants/fresh individuals, and writes logs and genome checkpoints.
- `src/bin/viewer.rs` replays saved genomes with Macroquad; it does not visualize internal brain activity.
- Configuration is strict TOML in `default.config` and `src/config.rs`; module-local unit tests cover the existing contracts.

Relevant limitations observed during the review:

- Survival age already saturates at the tick cap in the recorded runs, so age alone is not a sufficient measure for a learning experiment.
- Each generation uses a shared world seed, but the seed changes between generations; all-time-best comparisons therefore cross different worlds.
- Evaluation currently clones a brain before running it. Transient changes made only to that running clone would not automatically enter breeding or checkpoints.
- Existing checkpoints assume the current brain/sensor dimensions. Adding chemical sensors or plasticity parameters requires an explicit compatibility/versioning decision.
- Boundaries currently clamp the worm rather than causing death or providing wall sensors.

## 3. Why the direction changed

Further PCA analysis, neural visualization, and wall changes were deferred. A PCA of the recurrent weight matrix would not, by itself, establish which dimensions cause useful behavior, and the recorded evolutionary results suggested diminishing returns from tuning the same fixed-genome setup.

A food-only region-learning task was also found to be weak: the existing scent field directly guides the worm toward food, and fixed exploration or win-stay/lose-shift policies could solve many variants without synaptic plasticity.

The discussion therefore moved toward a task with an explicit, experienced consequence and a changing cue–value relationship.

## 4. Working design decisions

### 4.1 Learn chemical value globally

Value belongs to **chemical identity A or B globally**, not independently to each circular region.

At any time, one chemical is nourishing and the other is depleting. All regions containing the same chemical share its current value. When the mapping flips, all A and B regions reverse value together.

This is intentional: it tests chemical-value learning and generalization across locations. If each region had an independent value, chemical identity alone would not justify generalizing from one region to another.

### 4.2 Use persistent chemical regions instead of food

The proposed chemical task does not require food objects, food spawning, or food decay.

- The arena contains a fixed spatial distribution of small A and B regions during a run.
- A region has a finite radius; approximately 10 px was mentioned as an example, not as a finalized parameter.
- While the worm is inside a region, the chemical produces a continuous signed energy flux.
- The nourishing chemical increases energy; the depleting chemical decreases it.
- The spatial distribution remains unchanged when values flip.

This is conceptually different from food amount depletion: the chemical region persists, while its current value and energy effect can change.

### 4.3 Retain explicit punishment for the first experiment

The earlier no-explicit-poison alternative is not the current direction. The depleting chemical is intentionally aversive because it provides a clearer and stronger teaching signal.

The positive and negative rates still need tuning. Nourishment must be meaningful relative to basal and movement costs, while depletion should be clear enough to learn from but not so lethal that the worm dies before it can acquire or reverse an association.

### 4.4 Provide neutral chemical sensors, not a valence label

The proposed sensors include:

- direction information for chemical A;
- direction information for chemical B;
- an `inside_A` signal; and
- an `inside_B` signal.

Direction sensors support navigation. Inside sensors identify the worm's current chemical context. Neither should directly encode “good” or “bad”; valence must be inferred from experienced energy consequences.

Direction alone is insufficient to identify the current region or its value. The exact direction-field, occupancy, boundary, and overlap semantics remain to be specified.

### 4.5 Test acquisition, generalization, and reversal

The intended learned behavior is approximately:

- after experiencing a chemical's current value, treat other regions of that chemical consistently;
- avoid sampling every region of a known-bad chemical merely because it is at a different location;
- approach or remain in regions of the currently nourishing chemical; and
- update the association after a global value flip rather than retaining the old mapping indefinitely.

If several bad A regions must be sampled before the worm avoids a fourth A region, that may indicate location-specific learning or a sensor representation that does not preserve chemical identity across locations. It would not be the intended global chemical-value generalization.

## 5. Important experimental caveat

A static or non-plastic brain may still survive with a reactive policy such as:

> Stay while energy increases; leave when energy decreases; follow the other chemical's direction sensor.

A fixed recurrent brain may also implement win-stay/lose-shift using its internal state. Therefore, survival alone cannot demonstrate within-lifetime synaptic learning.

If instantaneous energy growth is available as a policy input, reactive behavior becomes especially easy. The experiment must distinguish:

- **reactive adaptation:** responding to the current energy signal; and
- **associative plasticity:** changing future responses because of previous cue–consequence pairings.

The comparison should use plastic and non-plastic brains with the same sensors, recurrent capacity, initial genomes where applicable, configurations, layouts, and seeds. A purely reactive control is not the only relevant baseline.

## 6. Flip timing and run length

The flip epoch has two opposing requirements:

- It must be long enough for travel, sampling, acquisition, and a measurable period of learned behavior.
- It must be short enough that several acquisition/reversal episodes fit within one run.

The previously mentioned 1000-tick flip interval and 4000-tick run cap are illustrative concerns, not finalized values. If 1000 ticks is too short for learning, simply fitting more flips into 4000 ticks is not a solution; the run window may need to be longer.

Random flips should have a minimum epoch duration so that repeated flips cannot cancel each other before the worm experiences either mapping. Initial value assignment and flip times should be randomized or counterbalanced so evolution cannot inherit a fixed answer or schedule.

## 7. Open decisions before implementation

The following items are not yet settled:

1. **Region layout:** Should the layout be fixed across runs, randomized across runs, or counterbalanced? What radii, spacing, overlap rules, and boundary conventions apply?
2. **Direction sensors:** Do they point to the nearest source, sum multiple sources, or use another field? How are direction and magnitude normalized?
3. **Inside sensors:** Are regions non-overlapping for the first version? What happens exactly at a boundary or in neutral space?
4. **Energy feedback:** Is instantaneous energy growth a policy input, a teaching signal only, or both? This determines how reactive the task is.
5. **Reinforcement signal:** Is learning driven by signed chemical flux, realized energy change, or reward prediction error? How are basal metabolism, movement costs, and the `e_max` cap handled? Realized positive gain can fall to zero at the cap.
6. **Timing of consequences:** Are effects immediate or delayed? Immediate feedback may not require eligibility traces; delayed consequences would make temporal credit assignment meaningful.
7. **Plasticity rule:** Which weights or biases are plastic, and what learning rate, bounds, decay, normalization, and reversible update rule apply?
8. **Eligibility traces and forgetting:** What trace decay is appropriate, and how are outdated associations weakened after a flip? Trace decay and synaptic forgetting are separate mechanisms.
9. **Inheritance:** Do acquired changes reset after each run, or are they inherited? The current evaluation clone naturally discards transient changes unless the design explicitly changes that behavior.
10. **Checkpoint format:** How are new sensors, plasticity parameters, and any learned state serialized and versioned?
11. **Evaluation and selection:** Which metrics demonstrate learning, and should evolutionary fitness remain age/energy based? Unlimited nourishing regions may make age saturate again.
12. **Network capacity:** Twenty internal neurons are not proven insufficient. They are a reasonable initial baseline, but capacity should only be changed based on controlled results.

## 8. Proposed validation sequence

Subject to explicit approval of the task contract:

1. **Finalize the minimal task specification.** Define the layout, sensors, energy fluxes, reinforcement timing, flip schedule, run length, and inheritance semantics before coding.
2. **Run a small pilot with fixed genomes.** Check that the task is navigable, mistakes are survivable, and there is enough time to acquire and reverse an association. Avoid immediately launching large, long evolutionary runs.
3. **Implement only the approved minimal mechanism.** Reuse existing simulation patterns where appropriate, but keep persistent chemical regions distinct from food amount/decay.
4. **Compare plastic and frozen recurrent controls.** Use matched configurations and seeds. Measure acquisition latency, reversal latency, bad-region exposure, energy economy, and generalization to unvisited regions of the same chemical.
5. **Interpret survival cautiously.** A survival difference alone is insufficient if a reactive non-plastic policy explains it. Look for experience-dependent changes and chemical-level generalization.
6. **Expand only after evidence.** Consider evolving plasticity parameters, delayed consequences, more regions, independent region values, or a different neuron count only if the minimal experiment shows a clear need.

Useful learning-specific measurements include:

- time to acquire the current A/B mapping;
- time to change behavior after a flip;
- number of bad regions entered after the mapping has been experienced;
- behavior toward an unvisited region of a known chemical;
- cumulative time in depleting regions; and
- realized energy and survival, reported separately from learning metrics.

## 9. Deferred or out of scope for the first iteration

- Wall sensing, boundary death, and other boundary changes.
- PCA/subspace analysis and internal-brain visualization.
- Obstacles and predators.
- Independent values for individual regions.
- A large search over neuron counts or network architectures.
- The earlier no-explicit-poison variant, unless the current aversive-chemical experiment is revisited deliberately.
- Adding many spatial sensors before the minimal chemical association task is shown to work.

## 10. Next planning decision

The next useful step is to finalize the **task contract**, especially:

- whether energy feedback is available directly to the policy;
- whether consequences are immediate or delayed;
- the minimum flip epoch and total run length;
- the region layout and sensor semantics; and
- whether acquired plastic changes reset or are inherited.

Those choices determine whether the experiment primarily tests reactive reversal, chemical-value association, eligibility-trace learning, or a combination that would be harder to interpret.
