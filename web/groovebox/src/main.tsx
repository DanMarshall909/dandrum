// Joins the two sides: the engine (the host, or silence) and the components, which never meet.
import React, { useEffect, useState } from 'react';
import { createRoot } from 'react-dom/client';
import { Pads, type PadsState } from './components/Pads';
import { selectEngine } from './engine/select.mjs';
import '../../shared/design-tokens.css';
import './styles.css';

// A refused call is the host's to explain and the developer's to read; a pad has nowhere to show it.
const engine = selectEngine(window, { onError: (error: unknown) => console.warn('Groovebox refused a call:', error) });
// The engine lives as long as the page: a browser may hide a page and show it again, and the pads
// release their own notes when it is hidden.

function Screen() {
  const [state, setState] = useState<PadsState | null>(null);
  useEffect(() => engine.onState(setState), []);
  return (
    <Pads state={state} silent={engine.silent}
      onNoteOn={(note, velocity) => engine.noteOn(note, velocity)} onNoteOff={(note) => engine.noteOff(note)} />
  );
}

createRoot(document.getElementById('root')!).render(<Screen />);
