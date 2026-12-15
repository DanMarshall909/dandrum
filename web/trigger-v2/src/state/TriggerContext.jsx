import React, { createContext, useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { createTriggerClient } from '../engine/client-factory.mjs';
import { createTriggerActions } from './trigger-actions.mjs';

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

  const actions = useMemo(
    () =>
      createTriggerActions({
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
      }),
    [applySessionSnapshot, client, generation, paramValues, recordFault],
  );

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
