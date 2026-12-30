#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecayCurve {
    Linear,
    Exponential,
}

impl DecayCurve {
    pub fn from_str(value: &str) -> Option<Self> {
        match value {
            "linear" => Some(Self::Linear),
            "exponential" => Some(Self::Exponential),
            _ => None,
        }
    }
}

/// A one-shot falling envelope. When its time changes it carries on from where
/// it is, only faster or slower.
#[derive(Clone, Copy, Debug)]
pub struct DecayEnvelope {
    curve: DecayCurve,
    level: f32,
    triggered: bool,
    /// The share of the decay that was over when `decay_frames` last changed.
    passed: f32,
    /// Frames since then.
    elapsed_frames: u64,
    decay_frames: f32,
}

impl DecayEnvelope {
    pub fn new(curve: DecayCurve) -> Self {
        Self {
            curve,
            level: 0.0,
            triggered: false,
            passed: 0.0,
            elapsed_frames: 0,
            decay_frames: 1.0,
        }
    }

    pub fn trigger(&mut self) {
        *self = Self {
            level: 1.0,
            triggered: true,
            ..Self::new(self.curve)
        };
    }

    pub fn reset(&mut self) {
        *self = Self::new(self.curve);
    }

    /// The level of this frame, for a decay that takes `decay_frames` in all.
    pub fn next(&mut self, decay_frames: f32) -> f32 {
        if !self.triggered {
            return self.level;
        }
        let decay_frames = decay_frames.max(1.0);
        if decay_frames != self.decay_frames {
            self.passed += self.elapsed_frames as f32 / self.decay_frames;
            self.elapsed_frames = 0;
            self.decay_frames = decay_frames;
        }
        let t = self.passed + self.elapsed_frames as f32 / decay_frames;
        self.level = match self.curve {
            DecayCurve::Linear => (1.0 - t).max(0.0),
            DecayCurve::Exponential => (-4.0 * t).exp(),
        };
        self.elapsed_frames += 1;
        self.triggered = self.level > 0.0;
        self.level
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(envelope: &mut DecayEnvelope, decay_frames: f32, frames: usize) -> f32 {
        (0..frames).fold(0.0, |_, _| envelope.next(decay_frames))
    }

    #[test]
    fn a_decay_carries_on_when_its_time_changes() {
        // After 50 of 100 frames, half of the decay is over; 100 of 400 more
        // frames are another quarter.
        for (curve, half, three_quarters) in [
            (DecayCurve::Linear, 0.5, 0.25),
            (DecayCurve::Exponential, (-2.0_f32).exp(), (-3.0_f32).exp()),
        ] {
            let mut envelope = DecayEnvelope::new(curve);
            envelope.trigger();
            run(&mut envelope, 100.0, 50);
            for (level, expected, moment) in [
                (envelope.next(400.0), half, "on the frame of the change"),
                (run(&mut envelope, 400.0, 100), three_quarters, "later"),
            ] {
                assert!(
                    (level - expected).abs() < 1.0e-5,
                    "{curve:?} should be at {expected} {moment}, but is at {level}"
                );
            }
        }
    }

    #[test]
    fn a_decay_ends_and_can_start_again() {
        let mut envelope = DecayEnvelope::new(DecayCurve::Linear);
        assert_eq!(envelope.next(10.0), 0.0, "it rests before its trigger");
        envelope.trigger();
        assert_eq!(envelope.next(10.0), 1.0, "it starts at its peak");
        assert_eq!(run(&mut envelope, 10.0, 20), 0.0, "it ends at zero");
        assert_eq!(envelope.next(1000.0), 0.0, "a longer time cannot revive it");
        envelope.trigger();
        assert_eq!(
            envelope.next(0.0),
            1.0,
            "it starts again, whatever its time"
        );
        envelope.reset();
        assert_eq!(envelope.next(10.0), 0.0, "a reset stops it");
    }
}
