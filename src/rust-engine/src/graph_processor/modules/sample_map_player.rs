//! Sample map player: picks a zone per note and plays its region.
//!
//! Inside a poly region the voices share one zone selection, so the region
//! queues each choice here before the step runs.

use crate::builtins::module_types::SAMPLE_MAP_CONTROL_INPUTS;
use crate::compiled_patch::{
    CompiledConstruction, CompiledSampleZone, SampleMapKeyLookup, SampleSelectionMode,
};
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

fn supports_step(step: &RenderStep) -> bool {
    step.input_buffers.len() == SAMPLE_MAP_CONTROL_INPUTS
        && !step.output_buffers.is_empty()
        && step.event_inputs.len() == 1
}

fn bind(context: &ModuleBindContext<'_>) -> Box<dyn PreparedStepExecutor> {
    let CompiledConstruction::SampleMapPlayer {
        zones,
        key_candidates,
        selection_mode,
        group_count,
        selection_seed,
        reject_new_while_active,
    } = &context.node.construction
    else {
        context.construction_mismatch()
    };
    Box::new(SampleMapPlayerStepExecutor {
        zones: zones.clone(),
        key_candidates: key_candidates.clone(),
        selection_mode: *selection_mode,
        reject_new_while_active: *reject_new_while_active,
        round_robin_counters: vec![0; *group_count].into_boxed_slice(),
        initial_seed: *selection_seed,
        rng_state: *selection_seed,
        selected_zone: None,
        selected_note: None,
        selected_pitch_ratio: 1.0,
        position: 0.0,
        active: false,
        queued_choices: Vec::with_capacity(context.event_queue_capacity),
    })
}

struct SampleMapPlayerStepExecutor {
    zones: Box<[CompiledSampleZone]>,
    key_candidates: SampleMapKeyLookup,
    selection_mode: SampleSelectionMode,
    reject_new_while_active: bool,
    round_robin_counters: Box<[usize]>,
    initial_seed: u64,
    rng_state: u64,
    selected_zone: Option<usize>,
    selected_note: Option<u8>,
    selected_pitch_ratio: f64,
    position: f64,
    active: bool,
    queued_choices: Vec<Option<usize>>,
}

impl PreparedStepExecutor for SampleMapPlayerStepExecutor {
    fn execute(&mut self, context: &mut PreparedStepContext<'_>, step: &RenderStep) {
        let events = context
            .event_queues
            .queue_ref(step.event_inputs[0].0)
            .map_or(&[][..], |queue| queue.events());
        let mut process_context = ProcessContext::new(
            context.arena,
            &step.input_buffers,
            &step.output_buffers,
            context.frames,
        );
        arena_processing::process_sample_map_player_state(
            &self.zones,
            &self.key_candidates,
            self.selection_mode,
            self.reject_new_while_active,
            &mut self.round_robin_counters,
            &mut self.rng_state,
            (!self.queued_choices.is_empty()).then_some(self.queued_choices.as_slice()),
            &mut self.selected_zone,
            &mut self.selected_note,
            &mut self.selected_pitch_ratio,
            &mut self.position,
            &mut self.active,
            &mut process_context,
            events,
        );
    }

    fn begin_block(&mut self) {
        self.queued_choices.clear();
    }

    fn queue_sample_zone_choice(&mut self, choice: Option<usize>) {
        if self.queued_choices.len() < self.queued_choices.capacity() {
            self.queued_choices.push(choice);
        }
    }

    fn reset_voice(&mut self) {
        self.round_robin_counters.fill(0);
        self.rng_state = self.initial_seed;
        self.selected_zone = None;
        self.selected_note = None;
        self.selected_pitch_ratio = 1.0;
        self.position = 0.0;
        self.active = false;
    }

    fn is_active(&self) -> bool {
        self.active
    }

    fn reset_all(&mut self) {
        self.reset_voice();
        self.queued_choices.clear();
    }
}
