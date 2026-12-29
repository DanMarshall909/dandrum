use num_complex::Complex;
use rustfft::{Fft, FftPlanner};
use std::sync::Arc;

pub struct SpectralProcessor {
    frame_size: usize,
    hop_size: usize,
    window: Vec<f64>,
    /// The sum of `window`: the magnitude a constant 1.0 has at 0 Hz.
    window_sum: f64,
    input_buf: Vec<f64>,
    output_buf: Vec<f64>,
    write_pos: usize,
    read_pos: usize,
    frames_processed: usize,
    mode: SpectralMode,
    threshold_db: f64,
    spectrum: Vec<Complex<f64>>,
    fft_scratch: Vec<Complex<f64>>,
    forward_fft: Arc<dyn Fft<f64>>,
    inverse_fft: Arc<dyn Fft<f64>>,
}

#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpectralMode {
    Passthrough,
    Gate,
}

impl SpectralProcessor {
    /// Frames overlap by half, so half a frame must be a whole number of samples.
    pub fn is_valid_frame_size(frame_size: usize) -> bool {
        frame_size > 0 && frame_size.is_multiple_of(2)
    }

    pub fn new(frame_size: usize, mode: SpectralMode) -> Self {
        let hop_size = frame_size / 2;
        let window = Self::hann_window(frame_size);
        let window_sum = window.iter().sum();
        let mut planner = FftPlanner::new();
        let forward_fft = planner.plan_fft_forward(frame_size);
        let inverse_fft = planner.plan_fft_inverse(frame_size);
        let scratch_len = forward_fft
            .get_inplace_scratch_len()
            .max(inverse_fft.get_inplace_scratch_len());
        Self {
            frame_size,
            hop_size,
            window,
            window_sum,
            input_buf: vec![0.0; frame_size],
            output_buf: vec![0.0; frame_size * 2],
            write_pos: 0,
            read_pos: 0,
            frames_processed: 0,
            mode,
            threshold_db: crate::kernel::builtins::SPECTRAL_DEFAULT_THRESHOLD_DB,
            spectrum: vec![Complex::new(0.0, 0.0); frame_size],
            fft_scratch: vec![Complex::new(0.0, 0.0); scratch_len],
            forward_fft,
            inverse_fft,
        }
    }

    /// Sets the gate threshold in decibels relative to full scale, where a
    /// sine of amplitude 1.0 centred on a bin reads 0 dB.
    pub fn set_threshold(&mut self, threshold_db: f64) {
        self.threshold_db = threshold_db;
    }

    fn hann_window(size: usize) -> Vec<f64> {
        (0..size)
            .map(|i| 0.5 * (1.0 - (std::f64::consts::TAU * i as f64 / size as f64).cos()))
            .collect()
    }

    pub fn process(&mut self, input: f32) -> f32 {
        let idx = self.write_pos % self.frame_size;
        self.input_buf[idx] = input as f64;
        self.write_pos += 1;

        if self.write_pos >= self.frame_size
            && (self.write_pos - self.frame_size).is_multiple_of(self.hop_size)
        {
            self.process_frame();
            self.frames_processed += 1;
        }

        if self.read_pos < self.write_pos && self.frames_processed > 0 {
            let out_idx = self.read_pos % (self.frame_size * 2);
            let sample = self.output_buf[out_idx];
            self.output_buf[out_idx] = 0.0;
            self.read_pos += 1;
            sample as f32
        } else {
            0.0
        }
    }

    /// The input as old as the sample `process` just returned, for mixing with
    /// it. The next input overwrites this slot.
    pub fn dry(&self) -> f32 {
        self.input_buf[self.write_pos % self.frame_size] as f32
    }

    fn process_frame(&mut self) {
        let start = self.write_pos % self.frame_size;
        for i in 0..self.frame_size {
            let idx = (start + i) % self.frame_size;
            self.spectrum[i] = Complex::new(self.input_buf[idx] * self.window[i], 0.0);
        }
        self.forward_fft
            .process_with_scratch(&mut self.spectrum, &mut self.fft_scratch);

        match self.mode {
            SpectralMode::Passthrough => {}
            SpectralMode::Gate => {
                let threshold_linear = 10.0_f64.powf(self.threshold_db / 20.0);
                for (index, bin) in self.spectrum.iter_mut().enumerate() {
                    // A sine splits evenly between a bin and its mirror image.
                    // The bins at 0 Hz and Nyquist are their own mirror.
                    let is_own_mirror = index == 0 || 2 * index == self.frame_size;
                    let full_scale = if is_own_mirror {
                        self.window_sum
                    } else {
                        self.window_sum / 2.0
                    };
                    if bin.norm() < threshold_linear * full_scale {
                        *bin = Complex::new(0.0, 0.0);
                    }
                }
            }
        }

        self.inverse_fft
            .process_with_scratch(&mut self.spectrum, &mut self.fft_scratch);

        let out_offset = (self.write_pos - self.frame_size) % (self.frame_size * 2);

        for i in 0..self.frame_size {
            let idx = (out_offset + i) % (self.frame_size * 2);
            self.output_buf[idx] += self.spectrum[i].re / self.frame_size as f64;
        }
    }

    pub fn reset(&mut self) {
        self.input_buf.fill(0.0);
        self.output_buf.fill(0.0);
        self.write_pos = 0;
        self.read_pos = 0;
        self.frames_processed = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rms_error(a: &[f32], b: &[f32]) -> f64 {
        let sum_sq: f64 = a
            .iter()
            .zip(b.iter())
            .map(|(x, y)| ((x - y) as f64).powi(2))
            .sum();
        (sum_sq / a.len() as f64).sqrt()
    }

    #[test]
    fn passthrough_approximates_input() {
        let mut proc = SpectralProcessor::new(256, SpectralMode::Passthrough);
        let frame_size = 256;
        let signal_len = 4096;
        let total_len = signal_len + frame_size;
        let freq = 2.0 * std::f64::consts::PI * 40.0 / 256.0;
        let input: Vec<f32> = (0..total_len)
            .map(|i| 0.5_f32 * (i as f32 * freq as f32).sin())
            .collect();
        let mut output = vec![0.0f32; total_len];

        for (i, &sample) in input.iter().enumerate() {
            output[i] = proc.process(sample);
        }

        // Compare overlapped steady-state region (skip frame latency + frame-size transient)
        let aligned_input = &input[frame_size..signal_len];
        let aligned_output = &output[frame_size - 1 + frame_size..frame_size - 1 + signal_len];
        let error = rms_error(aligned_input, aligned_output);
        let input_rms = rms_error(aligned_input, &vec![0.0f32; aligned_input.len()]);
        let db = 20.0 * (error / input_rms.max(1e-12)).log10();
        assert!(
            db < -60.0,
            "passthrough error {db:.1} dB (expected < -60 dB)"
        );
    }

    /// Runs `signal` through a gate, then drops the latency and the first
    /// frame, so frame `i` of the result lines up with `signal(frame_size + i)`.
    fn settled_gate_output(
        frame_size: usize,
        threshold_db: f64,
        signal: impl Fn(usize) -> f64,
    ) -> Vec<f32> {
        let mut gate = SpectralProcessor::new(frame_size, SpectralMode::Gate);
        gate.set_threshold(threshold_db);
        let output: Vec<f32> = (0..6 * frame_size)
            .map(|frame| gate.process(signal(frame) as f32))
            .collect();
        output[2 * frame_size - 1..].to_vec()
    }

    #[test]
    fn the_gate_threshold_is_the_same_level_at_every_frame_size() {
        const THRESHOLD_DB: f64 = -40.0;
        const MARGIN_DB: f64 = 1.0;
        let amplitude = |db: f64| 10.0_f64.powf(db / 20.0);
        for frame_size in [64, 256, 2048] {
            let sine = |frame: usize| (std::f64::consts::TAU * frame as f64 / 8.0 + 0.3).sin();
            let constant = |_: usize| -1.0;
            let nyquist = |frame: usize| if frame.is_multiple_of(2) { 1.0 } else { -1.0 };
            let shapes: [(&str, &dyn Fn(usize) -> f64); 3] = [
                ("sine", &sine),
                ("constant", &constant),
                ("nyquist", &nyquist),
            ];
            for (name, shape) in shapes {
                let quiet = amplitude(THRESHOLD_DB - MARGIN_DB);
                let gated = settled_gate_output(frame_size, THRESHOLD_DB, |i| quiet * shape(i));
                assert!(
                    gated.iter().all(|sample| *sample == 0.0),
                    "because a {name} 1 dB below the threshold is gated at {frame_size} frames"
                );

                let audible = amplitude(THRESHOLD_DB + MARGIN_DB);
                let passed = settled_gate_output(frame_size, THRESHOLD_DB, |i| audible * shape(i));
                for (index, sample) in passed.iter().enumerate() {
                    let expected = audible * shape(frame_size + index);
                    assert!(
                        (f64::from(*sample) - expected).abs() < 1e-6,
                        "because a {name} 1 dB above the threshold passes unchanged at {frame_size} frames: \
                         {index} was {sample}, expected {expected}"
                    );
                }
            }
        }
    }

    #[test]
    fn all_zero_in_all_zero_out() {
        let mut proc = SpectralProcessor::new(256, SpectralMode::Passthrough);
        for _ in 0..2048 {
            let out = proc.process(0.0);
            assert_eq!(out, 0.0, "zero in should give zero out");
        }
    }
}
