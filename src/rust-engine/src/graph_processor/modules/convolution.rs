//! Convolution: one partitioned impulse-response processor per channel.

use crate::convolution::Convolution;
use crate::graph_processor::arena_processing;
use crate::graph_processor::module_runtime::{ModuleBindContext, ModuleRuntime};
use crate::graph_processor::process_context::ProcessContext;
use crate::graph_processor::realtime_graph_processor::{PreparedStepContext, PreparedStepExecutor};
use crate::graph_processor::render_plan::RenderStep;

pub(in crate::graph_processor) static RUNTIME: ModuleRuntime = ModuleRuntime {
    supports_root_step: supports_step,
    supports_poly_child_step: supports_step,
    offline_only: false,
    bind,
};

/// Every audio channel plus the shared wet/dry mix.
fn supports_step(step: &RenderStep) -> bool {
    step.input_buffers.len() == step.output_buffers.len() + 1
}

fn bind(context: &ModuleBindContext<'_>) -> Box<dyn PreparedStepExecutor> {
    let ir = context
        .node
        .resources
        .impulse_response
        .as_ref()
        .map(|handle| handle.sample().mono_mix().into_owned())
        .or_else(|| {
            context
                .sampler_assets
                .get(context.node.id.as_str())
                .map(|sample| sample.mono_mix().into_owned())
        });
    let processors = (0..context.node.widest_output_channel_count())
        .map(|_| {
            let mut processor = Convolution::new();
            if let Some(ir) = ir.as_ref() {
                processor.load_ir(ir.clone());
            }
            processor
        })
        .collect();
    Box::new(ConvolutionStepExecutor { processors })
}

struct ConvolutionStepExecutor {
    processors: Box<[Convolution]>,
}

impl PreparedStepExecutor for ConvolutionStepExecutor {
    fn execute(&mut self, context: &mut PreparedStepContext<'_>, step: &RenderStep) {
        let mut process_context = ProcessContext::new(
            context.arena,
            &step.input_buffers,
            &step.output_buffers,
            context.frames,
        );
        arena_processing::process_convolution_processors(
            &mut self.processors,
            &mut process_context,
        );
    }

    fn reset_voice(&mut self) {
        for processor in self.processors.iter_mut() {
            processor.reset();
        }
    }
}
