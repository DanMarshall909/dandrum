//! A script that is ready for the audio thread: with memory of its own, and with its
//! failures kept for another thread to tell of.

use std::sync::Arc;

use crate::script::{RhaiScriptRuntime, ScriptExecutionError, ScriptModuleState};
use crate::script_memory::{POOL_BYTES, POOLS, ScriptMemory, is_current_exceeded};
use crate::script_report::ScriptReport;

pub(crate) struct LiveScript {
    runtime: RhaiScriptRuntime,
    state: ScriptModuleState,
    report: Arc<ScriptReport>,
    /// Set once the script wanted more memory than it has.
    is_stopped: bool,
    /// Nothing if there was none left. Dropped last, as the others may hold some of it.
    memory: Option<ScriptMemory>,
}

impl LiveScript {
    /// `name` is what the script is called where it is used.
    pub fn new(name: &str, runtime: RhaiScriptRuntime) -> Self {
        Self::with_memory(name, runtime, ScriptMemory::reserve())
    }

    fn with_memory(name: &str, runtime: RhaiScriptRuntime, memory: Option<ScriptMemory>) -> Self {
        let report = Arc::new(ScriptReport::new(name.to_owned()));
        if memory.is_none() {
            report.put(&format_args!(
                "no more than {POOLS} scripts can be ready at once"
            ));
        }
        Self {
            runtime,
            state: ScriptModuleState::default(),
            report,
            is_stopped: false,
            memory,
        }
    }

    pub fn report(&self) -> Arc<ScriptReport> {
        Arc::clone(&self.report)
    }

    pub fn forget_state(&mut self) {
        self.state = ScriptModuleState::default();
    }

    /// Runs `work` with the script, which takes no memory from the system meanwhile.
    /// False if it failed, or cannot run any more.
    pub fn run(
        &mut self,
        work: &mut dyn FnMut(
            &mut RhaiScriptRuntime,
            &mut ScriptModuleState,
        ) -> Result<(), ScriptExecutionError>,
    ) -> bool {
        let Self {
            runtime,
            state,
            report,
            is_stopped: is_stopped @ false,
            memory: Some(memory),
        } = self
        else {
            return false;
        };
        // An error may hold text of the pool, so it is told of and dropped in there.
        let is_done = memory.run(|| match work(runtime, state) {
            Ok(()) => true,
            Err(error) => {
                if !is_current_exceeded() {
                    report.put(&error);
                }
                false
            }
        });
        if memory.is_exceeded() {
            let limit = ScriptExecutionError::MemoryLimitExceeded { limit: POOL_BYTES };
            report.put(&format_args!(
                "{limit}, so it is not run again until it is loaded anew"
            ));
            *is_stopped = true;
            return false;
        }
        is_done
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::script::ScriptRuntimeLimits;

    #[test]
    fn a_script_without_memory_does_not_run_and_says_why() {
        let with_memory = |memory| {
            let runtime = RhaiScriptRuntime::compile_with_output_ports(
                "fn process(ctx) {}",
                ScriptRuntimeLimits::default(),
                Vec::new(),
                Vec::new(),
            );
            let mut script = LiveScript::with_memory("one", runtime.unwrap(), memory);
            let is_done = script.run(&mut |_, _| Ok(()));
            (is_done, script.report().take().unwrap_or_default())
        };
        assert_eq!(with_memory(ScriptMemory::reserve()), (true, String::new()));
        let (is_done, told) = with_memory(None);
        assert!(!is_done);
        assert!(
            told.contains("'one'") && told.contains("64 scripts"),
            "{told}"
        );
    }
}
