import { useContext } from 'react';
import { TriggerContext } from './TriggerContext.jsx';
import { resolvePlaybarPads, resolveSamplerParameterIds } from './parameter-roles.mjs';

function useTriggerContext() {
  const ctx = useContext(TriggerContext);
  if (!ctx) {
    throw new Error('Trigger hooks must be mounted inside <TriggerProvider>');
  }
  return ctx;
}

export function usePatch() {
  const { session, waveform } = useTriggerContext();
  const parameters = session?.document?.parameters ?? [];
  const { roles: samplerRoles, extraParameters } = resolveSamplerParameterIds(parameters);
  return {
    session,
    waveform,
    mode: session?.mode ?? 'preview',
    document: session?.document ?? null,
    parameters,
    samplerRoles,
    extraParameters,
    playbarPads: resolvePlaybarPads(session?.document),
    sources: session?.document?.sources ?? [],
    history: session?.connection?.history ?? { undoCount: 0, redoCount: 0 },
  };
}

export function useParameter(parameterId) {
  const { session, paramValues, actions } = useTriggerContext();
  const meta = (session?.document?.parameters ?? []).find((p) => p.id === parameterId) ?? null;
  const value = meta ? (paramValues[meta.id] ?? meta.normalisedValue ?? 0) : 0;
  return {
    meta,
    value,
    formattedValue: meta ? actions.formatValue(meta, value) : '',
    editableValue: meta ? actions.formatEditable(meta, value) : '',
    timingBadge: meta ? actions.formatTiming(meta) : '',
    beginGesture: () => meta && actions.beginGesture(meta.id),
    setValue: (next) => meta && actions.setParameter(meta.id, next),
    endGesture: () => meta && actions.endGesture(meta.id),
    stepBy: (steps) => meta && actions.stepParameter(meta, steps),
    reset: () => meta && actions.resetParameter(meta),
    commitText: (text) => (meta ? actions.commitParameterText(meta, text) : false),
  };
}

export function useSelection() {
  const { selectedNote, activeNotes, qwertyEnabled } = useTriggerContext();
  return { selectedNote, activeNotes, qwertyEnabled };
}

export function useTelemetry() {
  const { telemetry } = useTriggerContext();
  return telemetry;
}

export function useFaultLog() {
  const { faultLog, faultDrawerOpen, actions } = useTriggerContext();
  return {
    faults: faultLog,
    isOpen: faultDrawerOpen,
    setOpen: actions.setFaultDrawerOpen,
    clearFaults: actions.clearFaults,
  };
}

export function useActions() {
  return useTriggerContext().actions;
}
