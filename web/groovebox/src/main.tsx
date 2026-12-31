import React, { useEffect, useMemo, useRef, useState } from 'react';
import { createRoot } from 'react-dom/client';
import { connect } from './host.mjs';
import {
  FIRST_NOTE, KEY_VELOCITY, PAD_COUNT, createHeldNotes, moveBank, padForCode, padRows, velocityAt,
} from './pads.mjs';
import '../../shared/design-tokens.css';
import './styles.css';

type State = { track: number; playing: boolean; recording: boolean };
type Pad = { pad: number; number: number; note: number; key: string; name: string };
type Backend = {
  addEventListener: (name: string, listener: (payload: unknown) => void) => unknown;
  emitEvent: (name: string, payload: unknown) => void;
};
declare global {
  interface Window { __JUCE__?: { backend?: Backend } }
}

function Pads() {
  const [state, setState] = useState<State | null>(null);
  const [firstNote, setFirstNote] = useState(FIRST_NOTE);
  const [down, setDown] = useState<number[]>([]);
  const host = useMemo(() => connect(window.__JUCE__?.backend, setState), []);
  const held = useMemo(() => createHeldNotes((text: string) => host.send(text)), [host]);
  const bank = useRef(firstNote);
  bank.current = firstNote;

  const press = (source: string, note: number, velocity: number) => {
    held.press(source, note, velocity);
    setDown(held.notes());
  };
  const release = (source: string) => {
    held.release(source);
    setDown(held.notes());
  };

  useEffect(() => {
    const releaseAll = () => {
      held.releaseAll();
      setDown([]);
    };
    const keyDown = (event: KeyboardEvent) => {
      const pad = event.ctrlKey || event.metaKey || event.altKey ? null : padForCode(event.code);
      if (pad === null) return;
      event.preventDefault();
      // A repeat is the same press: it must not start a note that a bank change or a blur ended.
      if (event.repeat) return;
      press(`key:${event.code}`, bank.current + pad, KEY_VELOCITY);
    };
    const keyUp = (event: KeyboardEvent) => release(`key:${event.code}`);
    const hidden = () => { if (document.visibilityState !== 'visible') releaseAll(); };
    window.addEventListener('keydown', keyDown);
    window.addEventListener('keyup', keyUp);
    window.addEventListener('blur', releaseAll);
    window.addEventListener('pagehide', releaseAll);
    document.addEventListener('visibilitychange', hidden);
    return () => {
      releaseAll();
      window.removeEventListener('keydown', keyDown);
      window.removeEventListener('keyup', keyUp);
      window.removeEventListener('blur', releaseAll);
      window.removeEventListener('pagehide', releaseAll);
      document.removeEventListener('visibilitychange', hidden);
    };
  }, [held]);

  const changeBank = (direction: number) => {
    held.releaseAll();
    setDown([]);
    setFirstNote((current) => moveBank(current, direction));
  };
  const pointerDown = (event: React.PointerEvent<HTMLButtonElement>, pad: Pad) => {
    const box = event.currentTarget.getBoundingClientRect();
    event.currentTarget.setPointerCapture(event.pointerId);
    press(`pointer:${event.pointerId}`, pad.note, velocityAt((event.clientY - box.top) / box.height));
  };
  const pointerUp = (event: React.PointerEvent<HTMLButtonElement>) => release(`pointer:${event.pointerId}`);

  const lastNote = firstNote + PAD_COUNT - 1;
  return (
    <main className="pads-screen">
      <header className="pads-bar">
        <span className="pads-track">{state ? `Track ${state.track}` : 'Pads'}</span>
        {state?.recording && <span className="pads-flag pads-recording">REC</span>}
        {state?.playing && <span className="pads-flag">PLAY</span>}
        {host.silent && <span className="pads-flag pads-silent">Silent preview: no groovebox</span>}
        <span className="pads-bank">
          <button type="button" onClick={() => changeBank(-1)} disabled={moveBank(firstNote, -1) === firstNote}
            aria-label="Lower bank">−</button>
          <span aria-live="polite">Notes {firstNote}–{lastNote}</span>
          <button type="button" onClick={() => changeBank(1)} disabled={moveBank(firstNote, 1) === firstNote}
            aria-label="Higher bank">+</button>
        </span>
      </header>
      <section className="pads-grid" aria-label="Drum pads">
        {padRows(firstNote).flat().map((pad: Pad) => (
          <button type="button" key={pad.pad} className={down.includes(pad.note) ? 'pad pad-down' : 'pad'}
            aria-label={`Pad ${pad.number}, note ${pad.note}${pad.name ? `, ${pad.name}` : ''}`}
            onPointerDown={(event) => pointerDown(event, pad)} onPointerUp={pointerUp} onPointerCancel={pointerUp}
            onContextMenu={(event) => event.preventDefault()}>
            <span className="pad-name">{pad.name || `Note ${pad.note}`}</span>
            <span className="pad-foot"><span>{pad.note}</span><kbd>{pad.key.toUpperCase()}</kbd></span>
          </button>
        ))}
      </section>
      <footer className="pads-hint">Press lower on a pad for a louder hit.</footer>
    </main>
  );
}

createRoot(document.getElementById('root')!).render(<Pads />);
