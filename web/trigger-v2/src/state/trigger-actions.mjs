import {
  formatEditableValue,
  formatParameterValue,
  formatTimingBadge,
  parseParameterInput,
  stepNormalizedValue,
} from '../engine/metadata-format.mjs';

export function createTriggerActions({
  client,
  generation,
  paramValues,
  setParamValues,
  applySessionSnapshot,
  setSelectedNote,
  setActiveNotes,
  setTelemetry,
  setQwertyEnabled,
  setFaultDrawerOpen,
  setFaultLog,
  recordFault,
}) {
  async function runGuarded(fn, fallback = undefined) {
    try {
      return await fn();
    } catch (err) {
      recordFault(err);
      return fallback;
    }
  }

  return {
    beginGesture(parameterId) {
      return runGuarded(() => client.beginGesture(parameterId, generation));
    },
    setParameter(parameterId, normalizedValue) {
      setParamValues((prev) => ({ ...prev, [parameterId]: normalizedValue }));
      return runGuarded(() => client.setParameter(parameterId, normalizedValue, generation));
    },
    endGesture(parameterId) {
      return runGuarded(async () => {
        await client.endGesture(parameterId, generation);
        const snap = await client.getSession();
        await applySessionSnapshot(snap);
      });
    },
    stepParameter(meta, deltaSteps) {
      const current = paramValues[meta.id] ?? meta.normalisedValue ?? 0;
      const next = stepNormalizedValue(meta, current, deltaSteps);
      setParamValues((prev) => ({ ...prev, [meta.id]: next }));
      return runGuarded(async () => {
        await client.setParameter(meta.id, next, generation);
        const snap = await client.getSession();
        await applySessionSnapshot(snap);
      });
    },
    resetParameter(meta) {
      const target = meta.normalisedDefaultValue ?? 0;
      setParamValues((prev) => ({ ...prev, [meta.id]: target }));
      return runGuarded(async () => {
        await client.setParameter(meta.id, target, generation);
        const snap = await client.getSession();
        await applySessionSnapshot(snap);
      });
    },
    undo() {
      return runGuarded(async () => {
        const snap = await client.undo();
        await applySessionSnapshot(snap);
      });
    },
    redo() {
      return runGuarded(async () => {
        const snap = await client.redo();
        await applySessionSnapshot(snap);
      });
    },
    noteOn(note, velocity = 0.85) {
      setSelectedNote(note);
      setActiveNotes((prev) => new Set(prev).add(note));
      return runGuarded(async () => {
        await client.noteOn(note, velocity, generation);
        const t = await client.getTelemetry();
        setTelemetry(t);
      });
    },
    noteOff(note) {
      setActiveNotes((prev) => {
        const next = new Set(prev);
        next.delete(note);
        return next;
      });
      return runGuarded(() => client.noteOff(note, generation));
    },
    loadSampleFile(file) {
      if (!client.loadSampleFile) return Promise.resolve();
      return runGuarded(async () => {
        const snap = await client.loadSampleFile(file);
        await applySessionSnapshot(snap);
      });
    },
    updateRegion(patch) {
      if (!client.updateRegion) return Promise.resolve();
      return runGuarded(async () => {
        const snap = await client.updateRegion(patch);
        await applySessionSnapshot(snap);
      });
    },
    toggleLatencySimulation(enabled) {
      if (!client.toggleLatencySimulation) return Promise.resolve();
      return runGuarded(async () => {
        const snap = await client.toggleLatencySimulation(enabled);
        await applySessionSnapshot(snap);
      });
    },
    snapFrame: (targetFrame, minFrame, maxFrame) =>
      client.snapFrame
        ? client.snapFrame(targetFrame, minFrame, maxFrame)
        : Math.max(minFrame, Math.min(maxFrame, Math.round(targetFrame))),
    setQwertyEnabled,
    setFaultDrawerOpen,
    clearFaults: () => setFaultLog([]),
    formatValue: formatParameterValue,
    formatEditable: formatEditableValue,
    formatTiming: formatTimingBadge,
    commitParameterText(meta, rawText) {
      const next = parseParameterInput(meta, rawText);
      if (next === null) return Promise.resolve(false);
      setParamValues((prev) => ({ ...prev, [meta.id]: next }));
      return runGuarded(async () => {
        await client.setParameter(meta.id, next, generation);
        const snap = await client.getSession();
        await applySessionSnapshot(snap);
        return true;
      }, false);
    },
  };
}
