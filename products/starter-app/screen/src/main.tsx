// Joins the two sides: the product (or silence) and what is drawn, which never meet.
import React, { useEffect, useState } from 'react';
import { createRoot } from 'react-dom/client';
import { Screen, type Connection, type Control } from './Screen';
import {
  connect, connection, createNoteKey, moveControl, playsNotes, productDetails, readConnection, readControl,
} from './product-screen.mjs';
import './styles.css';

const details = productDetails(window);
// A refused call is the product's to explain and the developer's to read.
const report = (error: unknown) => console.warn('The product refused a call:', error);
const { bindings, silent } = connect(window, details, { onBadEvent: report });
const key = createNoteKey(bindings, { onError: report });
document.title = details.title;

function App() {
  const [shown, setShown] = useState<Connection>({
    status: silent ? connection.silent : connection.connecting, title: details.title, detail: '',
  });
  const [held, setHeld] = useState(false);
  const [controls, setControls] = useState<Control[]>(
    details.controls.map((name: string) => ({ name, normalised: 0, text: '', problem: '' })));
  const show = (changed: Control) =>
    setControls((all) => all.map((control) => (control.name === changed.name ? { ...control, ...changed } : control)));

  useEffect(() => {
    readConnection(bindings, details, silent).then((read: Connection) => {
      setShown(read);
      document.title = read.title;
    });
    for (const name of details.controls) readControl(bindings, name).then(show);
    // The product tells the page of a control that a host or its automation moved.
    const stopListening = bindings.onControlChanged((changed: Control) => show({ ...changed, problem: '' }));
    const release = () => { key.release(); setHeld(false); };
    // A page that is hidden or closed must not leave its note sounding.
    const onVisibility = () => { if (document.hidden) release(); };
    window.addEventListener('pagehide', release);
    document.addEventListener('visibilitychange', onVisibility);
    return () => {
      stopListening();
      window.removeEventListener('pagehide', release);
      document.removeEventListener('visibilitychange', onVisibility);
    };
  }, []);

  return (
    <Screen connection={shown} playsNotes={playsNotes(details)} held={held} controls={controls}
      onPress={() => { key.press(); setHeld(true); }}
      onRelease={() => { key.release(); setHeld(false); }}
      onControl={(name, normalised) => { moveControl(bindings, name, normalised).then(show); }} />
  );
}

createRoot(document.getElementById('root')!).render(<App />);
