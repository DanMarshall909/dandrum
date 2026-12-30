//! A slow random wander, as the parts of analog gear have. The same seed and
//! variant always wander the same way, so a patch sounds the same every time.

/// Spreads the seeds and variants of neighbours far apart.
const SPREAD: u32 = 0x9E37_79B9;

#[derive(Clone, Copy, Debug)]
pub struct Drift {
    seed: u32,
    variant: Option<u32>,
    random: u32,
    from: f32,
    to: f32,
    /// How much of the way between them is over.
    passed: f32,
}

impl Drift {
    pub fn new(seed: u32) -> Self {
        Self {
            seed,
            variant: None,
            random: 0,
            from: 0.0,
            to: 0.0,
            passed: 0.0,
        }
    }

    /// The next value, from -1 to 1. `step` is how much of the way to the next
    /// random value a frame covers, so that 0 holds still.
    pub fn next(&mut self, variant: u32, step: f32) -> f32 {
        if self.variant != Some(variant) {
            self.variant = Some(variant);
            self.random = mix(mix(self.seed) ^ variant);
            self.passed = 0.0;
            self.from = self.draw();
            self.to = self.draw();
        }
        let eased = self.passed * self.passed * (3.0 - 2.0 * self.passed);
        let value = self.from + (self.to - self.from) * eased;
        self.passed += step.clamp(0.0, 1.0);
        if self.passed >= 1.0 {
            self.passed -= 1.0;
            self.from = self.to;
            self.to = self.draw();
        }
        value
    }

    pub fn reset(&mut self) {
        *self = Self::new(self.seed);
    }

    fn draw(&mut self) -> f32 {
        self.random = self.random.wrapping_add(SPREAD);
        mix(self.random) as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}

/// The finishing steps of MurmurHash3: one changed bit changes about half of
/// the result.
fn mix(value: u32) -> u32 {
    let value = (value ^ (value >> 16)).wrapping_mul(0x85EB_CA6B);
    let value = (value ^ (value >> 13)).wrapping_mul(0xC2B2_AE35);
    value ^ (value >> 16)
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEP: f32 = 0.01;

    fn wander(seed: u32, variant: u32, frames: usize) -> Vec<f32> {
        let mut drift = Drift::new(seed);
        (0..frames).map(|_| drift.next(variant, STEP)).collect()
    }

    #[test]
    fn it_wanders_smoothly_over_the_whole_range() {
        let values = wander(1, 1, 100_000);
        let mean = values.iter().sum::<f32>() / values.len() as f32;
        let (low, high) = values.iter().fold((0.0_f32, 0.0_f32), |(low, high), &x| {
            (low.min(x), high.max(x))
        });
        assert!(
            low >= -1.0 && high <= 1.0 && low < -0.95 && high > 0.95 && mean.abs() < 0.05,
            "it should use all of -1 to 1 evenly, but goes from {low} to {high} around {mean}"
        );
        let jump = values
            .windows(2)
            .map(|pair| (pair[1] - pair[0]).abs())
            .fold(0.0, f32::max);
        // The steepest point of the easing curve between -1 and 1.
        assert!(
            jump <= 2.0 * 1.5 * STEP + 1.0e-6,
            "it should never jump, but moves by {jump} in one frame"
        );
    }

    #[test]
    fn seeds_and_variants_each_wander_their_own_way() {
        assert_eq!(
            wander(1, 1, 1_000),
            wander(1, 1, 1_000),
            "because a patch has to sound the same every time"
        );
        for (seed, variant) in [(1, 2), (2, 1), (0, 0)] {
            let (one, other) = (wander(1, 1, 50_000), wander(seed, variant, 50_000));
            let product: f32 = one.iter().zip(&other).map(|(a, b)| a * b).sum();
            let power: f32 = one.iter().map(|a| a * a).sum();
            let shared = product / power;
            assert!(
                shared.abs() < 0.15,
                "seed {seed} and variant {variant} should not follow 1 and 1, but share {shared}"
            );
        }
    }

    #[test]
    fn no_step_holds_a_value_that_depends_on_the_variant() {
        let mut drift = Drift::new(3);
        let held: Vec<f32> = (0..16)
            .map(|variant| {
                let first = drift.next(variant, 0.0);
                assert_eq!(
                    drift.next(variant, 0.0),
                    first,
                    "because a step of 0 stands still"
                );
                first
            })
            .collect();
        let spread = held.iter().map(|x| x * x).sum::<f32>() / 16.0;
        assert!(
            (0.15..0.6).contains(&spread),
            "sixteen variants should fill the range, but are {held:?}"
        );
        assert_eq!(
            drift.next(0, 0.0),
            held[0],
            "because going back to a variant brings its value back"
        );
    }

    #[test]
    fn reset_starts_over() {
        let mut drift = Drift::new(5);
        let first: Vec<f32> = (0..500).map(|_| drift.next(1, STEP)).collect();
        drift.reset();
        let again: Vec<f32> = (0..500).map(|_| drift.next(1, STEP)).collect();
        assert_eq!(first, again, "because a reset starts the wander over");
    }
}
