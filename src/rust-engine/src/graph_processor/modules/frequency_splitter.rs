//! Frequency splitter: low, mid and high bands through two crossovers per channel.

use crate::crossover::LinkwitzRiley4;
use crate::graph_processor::arena_processing;
use crate::graph_processor::module_runtime::{ModuleBindContext, ModuleRuntime};
use crate::graph_processor::process_context::ProcessContext;
use crate::graph_processor::realtime_graph_processor::{PreparedStepContext, PreparedStepExecutor};
use crate::graph_processor::render_plan::RenderStep;

/// `low`, `mid` and `high` for every audio channel.
const BANDS: usize = 3;
/// `crossover_hz`, after the audio channels.
const CONTROL_INPUTS: usize = 1;
/// Normalised crossovers before the first control sample retunes them.
pub(in crate::graph_processor) const INITIAL_LOW_CROSSOVER: f64 = 0.02;
pub(in crate::graph_processor) const INITIAL_HIGH_CROSSOVER: f64 = 0.08;

pub(in crate::graph_processor) static RUNTIME: ModuleRuntime = ModuleRuntime {
    supports_root_step: supports_step,
    supports_poly_child_step: supports_step,
    offline_only: false,
    bind,
};

fn supports_step(step: &RenderStep) -> bool {
    step.output_buffers.len().is_multiple_of(BANDS)
        && step.input_buffers.len() == step.output_buffers.len() / BANDS + CONTROL_INPUTS
}

fn bind(context: &ModuleBindContext<'_>) -> Box<dyn PreparedStepExecutor> {
    Box::new(FrequencySplitterStepExecutor {
        filters: (0..context.node.widest_output_channel_count())
            .map(|_| {
                (
                    LinkwitzRiley4::new(INITIAL_LOW_CROSSOVER),
                    LinkwitzRiley4::new(INITIAL_HIGH_CROSSOVER),
                )
            })
            .collect(),
        sample_rate: context.sample_rate as f64,
    })
}

struct FrequencySplitterStepExecutor {
    filters: Box<
        [(
            crate::crossover::LinkwitzRiley4,
            crate::crossover::LinkwitzRiley4,
        )],
    >,
    sample_rate: f64,
}

impl PreparedStepExecutor for FrequencySplitterStepExecutor {
    fn execute(&mut self, context: &mut PreparedStepContext<'_>, step: &RenderStep) {
        let mut process_context = ProcessContext::new(
            context.arena,
            &step.input_buffers,
            &step.output_buffers,
            context.frames,
        );
        arena_processing::process_frequency_splitter_states(
            &mut self.filters,
            self.sample_rate,
            &mut process_context,
        );
    }

    fn reset_voice(&mut self) {
        for (low, high) in self.filters.iter_mut() {
            low.reset();
            high.reset();
        }
    }
}
