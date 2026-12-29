use num_complex::Complex;
use rustfft::{Fft, FftPlanner};
use std::sync::Arc;

/// Uniformly partitioned convolution with a frequency-domain delay line.
///
/// The impulse response is cut into partitions of [`Self::BLOCK_SIZE`] taps,
/// each held as a spectrum. Every completed input block is transformed once
/// and kept in a ring of the most recent spectra. The output block is the sum
/// of `spectrum[k blocks ago] × partition[k]`, brought back with one inverse
/// transform; its second half overlaps into the next block.
///
/// Every product but the newest uses a spectrum that is known before the block
/// starts to fill, so those are summed evenly while it fills. The sample that
/// completes the block is left with one product and the two transforms.
pub struct Convolution {
    partitions: Vec<Vec<Complex<f32>>>,
    /// The spectra of the most recent input blocks, one per partition.
    history: Vec<Vec<Complex<f32>>>,
    /// Where the next input spectrum is written in `history`.
    history_head: usize,
    /// The block being gathered. Until overwritten, each slot still holds the
    /// input from one block ago, which is the latency-aligned dry signal.
    input_buffer: Vec<f32>,
    input_pos: usize,
    /// The wet output for the block being gathered.
    output_block: Vec<f32>,
    /// The second half of the last result, added to the next output block.
    overlap: Vec<f32>,
    wet: f32,
    forward: Arc<dyn Fft<f32>>,
    inverse: Arc<dyn Fft<f32>>,
    /// The spectrum of the next output block, summed while its input is
    /// gathered. Sized when built, like `scratch`.
    accumulator: Vec<Complex<f32>>,
    /// How many products of older blocks `accumulator` already holds.
    older_products_summed: usize,
    scratch: Vec<Complex<f32>>,
    /// Counts partition products, so tests can see how work is spread.
    #[cfg(test)]
    products_computed: usize,
}

impl Convolution {
    /// Partition/block size of the uniformly-partitioned overlap-add scheme.
    /// A full input block is accumulated before the first output block is
    /// produced, so this is exactly the processing latency in samples.
    pub const BLOCK_SIZE: usize = 512;
    /// Each transform covers one partition plus its overlap tail.
    const FFT_SIZE: usize = Self::BLOCK_SIZE * 2;
    const ZERO: Complex<f32> = Complex::new(0.0, 0.0);

    pub fn new() -> Self {
        let mut planner = FftPlanner::new();
        let forward = planner.plan_fft_forward(Self::FFT_SIZE);
        let inverse = planner.plan_fft_inverse(Self::FFT_SIZE);
        let scratch_len = forward
            .get_inplace_scratch_len()
            .max(inverse.get_inplace_scratch_len());
        Self {
            partitions: Vec::new(),
            history: Vec::new(),
            history_head: 0,
            input_buffer: vec![0.0; Self::BLOCK_SIZE],
            input_pos: 0,
            output_block: vec![0.0; Self::BLOCK_SIZE],
            overlap: vec![0.0; Self::BLOCK_SIZE],
            wet: 1.0,
            forward,
            inverse,
            accumulator: vec![Self::ZERO; Self::FFT_SIZE],
            older_products_summed: 0,
            scratch: vec![Self::ZERO; scratch_len],
            #[cfg(test)]
            products_computed: 0,
        }
    }

    /// Replaces the impulse response and sizes every buffer it needs. Call
    /// this while preparing, never while rendering: it allocates.
    pub fn load_ir(&mut self, ir: Vec<f32>) {
        self.partitions.clear();
        for chunk in ir.chunks(Self::BLOCK_SIZE) {
            let mut partition = vec![Self::ZERO; Self::FFT_SIZE];
            Self::transform(&self.forward, &mut self.scratch, chunk, &mut partition);
            self.partitions.push(partition);
        }
        self.history = vec![vec![Self::ZERO; Self::FFT_SIZE]; self.partitions.len()];
        self.reset();
    }

    pub fn set_wet(&mut self, wet: f32) {
        self.wet = wet.clamp(0.0, 1.0);
    }

    pub fn reset(&mut self) {
        self.input_buffer.fill(0.0);
        self.input_pos = 0;
        self.output_block.fill(0.0);
        self.overlap.fill(0.0);
        for spectrum in &mut self.history {
            spectrum.fill(Self::ZERO);
        }
        self.history_head = 0;
        self.clear_sum();
    }

    fn clear_sum(&mut self) {
        self.accumulator.fill(Self::ZERO);
        self.older_products_summed = 0;
    }

    /// Writes the spectrum of `samples`, zero-padded to the transform size.
    fn transform(
        forward: &Arc<dyn Fft<f32>>,
        scratch: &mut [Complex<f32>],
        samples: &[f32],
        spectrum: &mut [Complex<f32>],
    ) {
        spectrum.fill(Self::ZERO);
        for (slot, sample) in spectrum.iter_mut().zip(samples) {
            slot.re = *sample;
        }
        forward.process_with_scratch(spectrum, scratch);
    }

    pub fn process(&mut self, input: f32) -> f32 {
        let dry = self.input_buffer[self.input_pos];
        let wet_sample = self.output_block[self.input_pos];
        self.input_buffer[self.input_pos] = input;
        self.input_pos += 1;
        self.sum_older_products();

        if self.input_pos == Self::BLOCK_SIZE {
            self.process_block();
            self.input_pos = 0;
        }

        if self.partitions.is_empty() {
            return dry;
        }
        dry * (1.0 - self.wet) + wet_sample * self.wet
    }

    /// Brings the sum up to the share due at this point in the block. All the
    /// older products are in it once the block is full.
    fn sum_older_products(&mut self) {
        let older = self.partitions.len().saturating_sub(1);
        let due = older * self.input_pos / Self::BLOCK_SIZE;
        while self.older_products_summed < due {
            self.older_products_summed += 1;
            self.add_product(self.older_products_summed);
        }
    }

    /// Adds the product of one partition and the input block it meets, which
    /// is the one from `blocks_ago` blocks before the block being gathered.
    fn add_product(&mut self, blocks_ago: usize) {
        let partition_count = self.partitions.len();
        let index = (self.history_head + partition_count - blocks_ago) % partition_count;
        for ((sum, input), response) in self
            .accumulator
            .iter_mut()
            .zip(&self.history[index])
            .zip(&self.partitions[blocks_ago])
        {
            *sum += input * response;
        }
        #[cfg(test)]
        {
            self.products_computed += 1;
        }
    }

    fn process_block(&mut self) {
        let partition_count = self.partitions.len();
        if partition_count == 0 {
            return;
        }

        Self::transform(
            &self.forward,
            &mut self.scratch,
            &self.input_buffer,
            &mut self.history[self.history_head],
        );

        self.add_product(0);
        self.history_head = (self.history_head + 1) % partition_count;

        self.inverse
            .process_with_scratch(&mut self.accumulator, &mut self.scratch);

        // rustfft does not normalise, so scale by the transform size.
        let scale = 1.0 / Self::FFT_SIZE as f32;
        let (head, tail) = self.accumulator.split_at(Self::BLOCK_SIZE);
        for (((output, overlap), now), next) in self
            .output_block
            .iter_mut()
            .zip(&mut self.overlap)
            .zip(head)
            .zip(tail)
        {
            *output = now.re * scale + *overlap;
            *overlap = next.re * scale;
        }
        self.clear_sum();
    }
}

impl Default for Convolution {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_allocator::count_current_thread_allocations;

    const LATENCY: usize = Convolution::BLOCK_SIZE;

    fn convolution(ir: Vec<f32>, wet: f32) -> Convolution {
        let mut conv = Convolution::new();
        conv.load_ir(ir);
        conv.set_wet(wet);
        conv
    }

    /// Render a unit impulse at frame 0 followed by silence.
    fn impulse_response(conv: &mut Convolution, frames: usize) -> Vec<f32> {
        (0..frames)
            .map(|frame| conv.process(if frame == 0 { 1.0 } else { 0.0 }))
            .collect()
    }

    /// Every frame must be `expected` at its listed index and silent elsewhere.
    fn assert_sparse(output: &[f32], expected: &[(usize, f32)], reason: &str) {
        for (frame, sample) in output.iter().enumerate() {
            let want = expected
                .iter()
                .find(|(index, _)| *index == frame)
                .map_or(0.0, |(_, value)| *value);
            assert!(
                (sample - want).abs() < 1e-5,
                "{reason}: frame {frame} was {sample}, expected {want}"
            );
        }
    }

    #[test]
    fn a_response_longer_than_one_partition_is_heard_in_full() {
        let mut ir = vec![0.0; 1301];
        ir[0] = 0.5;
        ir[700] = -0.25;
        ir[1300] = 0.125;
        let mut conv = convolution(ir, 1.0);

        let output = impulse_response(&mut conv, 4 * LATENCY);

        assert_sparse(
            &output,
            &[
                (LATENCY, 0.5),
                (LATENCY + 700, -0.25),
                (LATENCY + 1300, 0.125),
            ],
            "because every tap sounds at its own index after the latency",
        );
    }

    #[test]
    fn consecutive_blocks_overlap_into_a_steady_sum() {
        const TAPS: usize = 600;
        let mut conv = convolution(vec![0.01; TAPS], 1.0);

        let output: Vec<f32> = (0..4 * LATENCY).map(|_| conv.process(1.0)).collect();

        let settled = LATENCY + TAPS - 1;
        assert!(
            (output[LATENCY] - 0.01).abs() < 1e-5,
            "because one tap has been reached at the latency, got {}",
            output[LATENCY]
        );
        assert!(
            (output[settled - 1] - 5.99).abs() < 1e-4,
            "because one tap is still unreached the frame before settling, got {}",
            output[settled - 1]
        );
        for (frame, sample) in output.iter().enumerate().skip(settled) {
            assert!(
                (sample - 6.0).abs() < 1e-4,
                "because all 600 taps of 0.01 sum to 6.0 once reached: frame {frame} was {sample}"
            );
        }
    }

    #[test]
    fn the_dry_signal_arrives_at_the_declared_latency() {
        let mut conv = convolution(vec![0.5, -0.25], 0.0);

        let output = impulse_response(&mut conv, 3 * LATENCY);

        assert_sparse(
            &output,
            &[(LATENCY, 1.0)],
            "because the dry path is delayed to line up with the wet path",
        );
    }

    #[test]
    fn a_half_wet_unit_response_equals_the_delayed_input() {
        let mut conv = convolution(vec![1.0], 0.5);

        let output = impulse_response(&mut conv, 3 * LATENCY);

        assert_sparse(
            &output,
            &[(LATENCY, 1.0)],
            "because aligned wet and dry halves add back to the input",
        );
    }

    #[test]
    fn no_impulse_response_is_a_delay_of_the_declared_latency() {
        let mut conv = Convolution::new();
        conv.set_wet(0.5);

        let output = impulse_response(&mut conv, 3 * LATENCY);

        assert_sparse(
            &output,
            &[(LATENCY, 1.0)],
            "because the module still reports one partition of latency",
        );
    }

    /// The impulse sits late in the second block, so at reset its spectrum is
    /// held away from the ring's start, its first tap is waiting in the output
    /// block and its second is in the overlap.
    #[test]
    fn reset_clears_held_spectra_and_overlap() {
        const IMPULSE_FRAME: usize = LATENCY + 500;
        let mut ir = vec![0.0; 1301];
        ir[5] = 0.25;
        ir[100] = 0.5;
        ir[1300] = 0.125;
        let mut conv = convolution(ir, 0.5);
        for frame in 0..2 * LATENCY {
            conv.process(if frame == IMPULSE_FRAME { 1.0 } else { 0.0 });
        }

        conv.reset();
        let output: Vec<f32> = (0..5 * LATENCY).map(|_| conv.process(0.0)).collect();

        assert!(
            output.iter().all(|&sample| sample == 0.0),
            "because reset drops held input, spectra and overlap"
        );
    }

    #[test]
    fn reloading_a_response_replaces_the_old_one() {
        let mut conv = convolution(vec![0.0; 1500], 1.0);
        conv.load_ir(vec![-0.5]);

        let output = impulse_response(&mut conv, 3 * LATENCY);

        assert_sparse(
            &output,
            &[(LATENCY, -0.5)],
            "because only the newest response is rendered",
        );
    }

    #[test]
    fn a_multi_partition_response_renders_without_allocation() {
        let mut conv = convolution(vec![0.01; 1500], 0.5);

        let allocations = count_current_thread_allocations(|| {
            for _ in 0..5 * LATENCY {
                conv.process(1.0);
            }
            conv.reset();
            conv.process(1.0);
        });

        assert_eq!(
            allocations, 0,
            "because every buffer is sized when the response is loaded"
        );
    }

    /// Repeatable signed noise between -0.5 and 0.5.
    fn noise(seed: u32, len: usize) -> Vec<f32> {
        let mut state = seed;
        (0..len)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                state as f32 / u32::MAX as f32 - 0.5
            })
            .collect()
    }

    #[test]
    fn a_spread_response_matches_direct_convolution() {
        const TAPS: usize = 5 * LATENCY + 77;
        const FRAMES: usize = 8 * LATENCY;
        let ir: Vec<f32> = noise(7, TAPS).iter().map(|tap| tap * 0.05).collect();
        let input = noise(99, FRAMES);
        let mut conv = convolution(ir.clone(), 1.0);

        let output: Vec<f32> = input.iter().map(|sample| conv.process(*sample)).collect();

        for (frame, sample) in output.iter().enumerate() {
            let expected: f64 = frame.checked_sub(LATENCY).map_or(0.0, |newest| {
                (0..=newest.min(TAPS - 1))
                    .map(|tap| f64::from(ir[tap]) * f64::from(input[newest - tap]))
                    .sum()
            });
            assert!(
                (f64::from(*sample) - expected).abs() < 1e-4,
                "because every partition meets its own input block: frame {frame} was {sample}, expected {expected}"
            );
        }
    }

    #[test]
    fn a_reset_part_way_through_a_block_leaves_silence() {
        let mut conv = convolution(noise(7, 5 * LATENCY), 0.5);
        for sample in noise(99, 3 * LATENCY + LATENCY / 2) {
            conv.process(sample);
        }

        conv.reset();
        let output: Vec<f32> = (0..8 * LATENCY).map(|_| conv.process(0.0)).collect();

        assert!(
            output.iter().all(|&sample| sample == 0.0),
            "because reset drops a partly summed output block"
        );
    }

    #[test]
    fn a_short_callback_computes_only_its_share_of_products() {
        const PARTITIONS: usize = 41;
        const CALLBACK: usize = 32;
        /// 32/512 of the 40 older products, rounded up, plus the newest one.
        const MOST_PRODUCTS: usize = 4;
        const BLOCKS: usize = 3;
        let mut conv = convolution(vec![0.01; PARTITIONS * LATENCY], 1.0);

        for callback in 0..BLOCKS * LATENCY / CALLBACK {
            let before = conv.products_computed;
            for _ in 0..CALLBACK {
                conv.process(1.0);
            }
            let products = conv.products_computed - before;
            assert!(
                products <= MOST_PRODUCTS,
                "because the block's work is spread evenly: callback {callback} computed {products} products"
            );
        }

        assert_eq!(
            conv.products_computed,
            BLOCKS * PARTITIONS,
            "because every partition still contributes once to every block"
        );
    }

    #[test]
    fn extreme_input_stays_finite() {
        let mut conv = convolution(vec![0.5, -0.25, 0.1], 1.0);

        for input in [-1e5, -100.0, -1.0, 0.0, 1.0, 100.0, 1e5] {
            for _ in 0..LATENCY {
                let out = conv.process(input);
                assert!(out.is_finite(), "because {input} must not overflow: {out}");
            }
        }
    }
}
