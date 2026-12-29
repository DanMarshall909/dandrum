use super::FilterAlgorithm;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BiquadMode {
    Lowpass,
    Highpass,
    Peaking,
}

/// A two-pole filter as two trapezoidal integrators in a loop (a state-variable
/// filter). It has the frequency response of the usual biquad formulas, and
/// because it stores the integrators' levels instead of past outputs, what it
/// stores stays bounded by the input however its settings change.
pub struct BiquadFilter {
    integrators: [f64; 2],
    last_input: f64,
    /// How the loop's input, first and second integrator feed the integrators.
    loop_gains: [f64; 3],
    /// How much of the input and of each integrator is heard.
    mix: [f64; 3],
    mode: BiquadMode,
    cutoff_norm: f64,
    q: f64,
    gain_db: f64,
}

impl BiquadFilter {
    pub fn new_lowpass(cutoff_norm: f64, q: f64) -> Self {
        Self::new(BiquadMode::Lowpass, cutoff_norm, q, 0.0)
    }

    pub fn new_highpass(cutoff_norm: f64, q: f64) -> Self {
        Self::new(BiquadMode::Highpass, cutoff_norm, q, 0.0)
    }

    pub fn new_peaking(cutoff_norm: f64, q: f64, gain_db: f64) -> Self {
        Self::new(BiquadMode::Peaking, cutoff_norm, q, gain_db)
    }

    fn new(mode: BiquadMode, cutoff_norm: f64, q: f64, gain_db: f64) -> Self {
        let mut filter = Self {
            integrators: [0.0; 2],
            last_input: 0.0,
            loop_gains: [0.0; 3],
            mix: [0.0; 3],
            mode,
            cutoff_norm,
            q,
            gain_db,
        };
        filter.update_coefficients();
        filter
    }

    pub fn set_coefficients_lowpass(&mut self, cutoff_norm: f64, q: f64) {
        self.set_loop(cutoff_norm, 1.0 / q);
        self.mix = [0.0, 0.0, 1.0];
    }

    pub fn set_coefficients_highpass(&mut self, cutoff_norm: f64, q: f64) {
        let damping = 1.0 / q;
        self.set_loop(cutoff_norm, damping);
        self.mix = [1.0, -damping, -1.0];
    }

    pub fn set_coefficients_peaking(&mut self, cutoff_norm: f64, q: f64, gain_db: f64) {
        let gain = 10.0_f64.powf(gain_db / 40.0);
        let damping = 1.0 / (q * gain);
        self.set_loop(cutoff_norm, damping);
        self.mix = [1.0, damping * (gain * gain - 1.0), 0.0];
    }

    fn set_loop(&mut self, cutoff_norm: f64, damping: f64) {
        let g = (std::f64::consts::PI * cutoff_norm).tan();
        let a1 = 1.0 / (1.0 + g * (g + damping));
        self.loop_gains = [a1, g * a1, g * g * a1];
    }

    /// Reduces ringing to `ratio` of its level when Q falls by that ratio. The
    /// high-pass and peaking modes hear the first integrator in proportion to
    /// 1 / Q, so ringing kept from a high Q would burst out. The second one also
    /// carries the input's low frequencies, so only its distance from the input
    /// shrinks.
    fn shed_ringing(&mut self, ratio: f64) {
        let [first, second] = self.integrators;
        self.integrators = [
            first * ratio,
            self.last_input + (second - self.last_input) * ratio,
        ];
    }

    fn update_coefficients(&mut self) {
        match self.mode {
            BiquadMode::Lowpass => self.set_coefficients_lowpass(self.cutoff_norm, self.q),
            BiquadMode::Highpass => self.set_coefficients_highpass(self.cutoff_norm, self.q),
            BiquadMode::Peaking => {
                self.set_coefficients_peaking(self.cutoff_norm, self.q, self.gain_db)
            }
        }
    }
}

impl FilterAlgorithm for BiquadFilter {
    fn process(&mut self, input: f32) -> f32 {
        let x = input as f64;
        let [first, second] = self.integrators;
        let [a1, a2, a3] = self.loop_gains;
        let error = x - second;
        let band = a1 * first + a2 * error;
        let low = second + a2 * first + a3 * error;
        self.integrators = [2.0 * band - first, 2.0 * low - second];
        self.last_input = x;
        (self.mix[0] * x + self.mix[1] * band + self.mix[2] * low) as f32
    }

    fn reset(&mut self) {
        self.integrators = [0.0; 2];
        self.last_input = 0.0;
    }

    fn set_cutoff(&mut self, hz: f64, sample_rate: f64) {
        self.cutoff_norm = (hz / sample_rate).clamp(0.0, 0.49);
        self.update_coefficients();
    }

    fn set_resonance_control(&mut self, control: f32) {
        self.set_resonance(0.1 + control as f64 * 9.9);
    }

    fn set_resonance(&mut self, q: f64) {
        let q = q.clamp(0.1, 20.0);
        if self.mode != BiquadMode::Lowpass && q < self.q {
            self.shed_ringing(q / self.q);
        }
        self.q = q;
        self.update_coefficients();
    }

    fn set_gain_db(&mut self, db: f64) {
        self.gain_db = db;
        self.update_coefficients();
    }
}
