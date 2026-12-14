import React, { createContext, useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { createTriggerClient } from '../engine/client-factory.mjs';
import { formatEditableValue, formatParameterValue, formatTimingBadge, parseParameterInput, stepNormalizedValue } from '../engine/metadata-format.mjs';

export const TriggerContext = createContext(null);

const toFaultEntry = (error, fallback = {}) => ({
  id: `${Date.now()}-${Math.random().toString(16).slice(2, 7)}`,
  timestamp: new Date().toISOString().slice(11, 19),
  code: error?.code ?? fallback.code ?? 'commandRejected',
  message: error?.message ?? String(error),
  details: error?.details ?? fallback.details ?? null,
  revision: error?.revision ?? fallback.revision,
  generation: error?.generation ?? fallback.generation,
});

export function TriggerProvider({ client: injectedClient, children }) {
  const clientRef = useRef(injectedClient ?? null);
  if (!clientRef.current) {
    clientRef.current = createTriggerClient();
  }
  const client = clientRef.current;

  const [session, setSession] = useState(null);
  const [waveform, setWaveform] = useState(null);
  const [telemetry, setTelemetry] = useState({
    outputPeaksDb: [-90, -90],
    latency: { totalSamples: 0, sampleRateHz: 48000, totalMs: 0, contributors: [], compensations: [] },
    generation: 1,
    revision: '1',
    jobActive: false,
  });
  const [paramValues, setParamValues] = useState({});
  const [selectedNote, setSelectedNote] = useState(60);
  const [activeNotes, setActiveNotes] = useState(() => new Set());
  const [qwertyEnabled, setQwertyEnabled] = useState(false);
  const [faultLog, setFaultLog] = useState([]);
  const [faultDrawerOpen, setFaultDrawerOpen] = useState(false);

  const applySessionSnapshot = useCallback(async (snap) => {
    setSession(snap);
    setTelemetry((prev) => ({
      ...prev,
      latency: snap.document?.latency ?? prev.latency,
      generation: snap.document?.generation ?? prev.generation,
      revision: snap.connection?.revision ?? prev.revision,
    }));
    const nextValues = {};
    for (const p of snap.document?.parameters ?? []) {
      nextValues[p.id] = p.normalisedValue;
    }
    setParamValues(nextValues);
    if ((snap.document?.sources?.length ?? 0) > 0) {
      const wave = await client.getWaveform(0, 1024);
      setWaveform(wave);
    }
  }, [client]);

  const recordFault = useCallback((error) => {
    const entry = toFaultEntry(error);
    setFaultLog((prev) => [entry, ...prev].slice(0, 64));
    return entry;
  }, []);

  useEffect(() => {
    let cancelled = false;
    client.getSession().then((snap) => {
      if (!cancelled) applySessionSnapshot(snap);
    }).catch(recordFault);

    const timer = setInterval(() => {
      client.getTelemetry().then((t) => {
        if (!cancelled) setTelemetry(t);
      }).catch(() => {});
    }, 80);

    return () => {
      cancelled = true;
      clearInterval(timer);
    };
  }, [applySessionSnapshot, client, recordFault]);

  const generation = session?.document?.generation ?? telemetry.generation ?? 1;

  const actions = useMemo(() => ({
    async beginGesture(parameterId) {
      await client.beginGesture(parameterId, generation);
    },
    async setParameter(parameterId, normalizedValue) {
      setParamValues((prev) => ({ ...prev, [parameterId]: normalizedValue }));
      await client.setParameter(parameterId, normalizedValue, generation);
    },
    async endGesture(parameterId) {
      await client.endGesture(parameterId, generation);
      const snap = await client.getSession();
      await applySessionSnapshot(snap);
    },
    async stepParameter(meta, deltaSteps) {
      const current = paramValues[meta.id] ?? meta.normalisedValue ?? 0;
      const next = stepNormalizedValue(meta, current, deltaSteps);
      setParamValues((prev) => ({ ...prev, [meta.id]: next }));
      await client.setParameter(meta.id, next, generation);
      const snap = await client.getSession();
      await applySessionSnapshot(snap);
    },
    async resetParameter(meta) {
      const target = meta.normalisedDefaultValue ?? 0;
      setParamValues((prev) => ({ ...prev, [meta.id]: target }));
      await client.setParameter(meta.id, target, generation);
      const snap = await client.getSession();
      await applySessionSnapshot(snap);
    },
    async undo() {
      const snap = await client.undo();
      await applySessionSnapshot(snap);
    },
    async redo() {
      const snap = await client.redo();
      await applySessionSnapshot(snap);
    },
    async noteOn(note, velocity = 0.85) {
      setSelectedNote(note);
      setActiveNotes((prev) => new Set(prev).add(note));
      try {
        await client.noteOn(note, velocity, generation);
        const t = await client.getTelemetry();
        setTelemetry(t);
      } catch (err) {
        recordFault(err);
      }
    },
    async noteOff(note) {
      setActiveNotes((prev) => {
        const next = new Set(prev);
        next.delete(note);
        return next;
      });
      await client.noteOff(note, generation);
    },
    async loadSampleFile(file) {
      if (!client.loadSampleFile) return;
      try {
        const snap = await client.loadSampleFile(file);
        await applySessionSnapshot(snap);
      } catch (err) {
        recordFault(err);
      }
    },
    async updateRegion(patch) {
      if (!client.updateRegion) return;
      try {
        const snap = await client.updateRegion(patch);
        await applySessionSnapshot(snap);
      } catch (err) {
        recordFault(err);
      }
    },
    async toggleLatencySimulation(enabled) {
      if (!client.toggleLatencySimulation) return;
      const snap = await client.toggleLatencySimulation(enabled);
      await applySessionSnapshot(snap);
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
    async commitParameterText(meta, rawText) {
      const next = parseParameterInput(meta, rawText);
      if (next === null) return false;
      setParamValues((prev) => ({ ...prev, [meta.id]: next }));
      await client.setParameter(meta.id, next, generation);
      const snap = await client.getSession();
      await applySessionSnapshot(snap);
      return true;
    },
  }), [applySessionSnapshot, client, generation, paramValues, recordFault]);

  const value = useMemo(() => ({
    session,
    waveform,
    telemetry,
    paramValues,
    selectedNote,
    activeNotes,
    qwertyEnabled,
    faultLog,
    faultDrawerOpen,
    actions,
  }), [activeNotes, actions, faultDrawerOpen, faultLog, paramValues, qwertyEnabled, selectedNote, session, telemetry, waveform]);

  return <TriggerContext.Provider value={value}>{children}</TriggerContext.Provider>;
}
