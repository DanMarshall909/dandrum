// What the page draws. It is given values and callbacks and never reaches the product itself.
import React from 'react';

export type Connection = { status: 'silent' | 'connecting' | 'connected' | 'failed'; title: string; detail: string };
export type Control = { name: string; normalised: number; text: string; problem: string };

type Props = {
  connection: Connection;
  playsNotes: boolean;
  held: boolean;
  controls: Control[];
  onPress: () => void;
  onRelease: () => void;
  onControl: (name: string, normalised: number) => void;
};

const STEPS = 1000;

function connectionText({ status, detail }: Connection) {
  if (status === 'silent') return 'Silent preview: no product is connected, so this page makes no sound.';
  if (status === 'connecting') return 'Connecting to the product…';
  if (status === 'connected') return 'Connected to the product.';
  return `Not connected: ${detail || 'the product did not answer'}`;
}

export function Screen({ connection, playsNotes, held, controls, onPress, onRelease, onControl }: Props) {
  const isKey = (event: React.KeyboardEvent) => event.key === ' ' || event.key === 'Enter';
  return (
    <main className="product">
      <h1>{connection.title}</h1>
      <p className={`connection connection-${connection.status}`} role="status">{connectionText(connection)}</p>
      {playsNotes ? (
        <button type="button" className={held ? 'key key-held' : 'key'} aria-pressed={held}
          onPointerDown={onPress} onPointerUp={onRelease} onPointerLeave={onRelease} onPointerCancel={onRelease} onBlur={onRelease}
          onKeyDown={(event) => { if (isKey(event) && !event.repeat) onPress(); }}
          onKeyUp={(event) => { if (isKey(event)) onRelease(); }}>
          Play a note
        </button>
      ) : (
        <p className="no-notes">An effect has no notes to play: it changes the sound sent through it.</p>
      )}
      {controls.length > 0 && (
        <section className="controls" aria-label="Controls">
          {controls.map((control) => (
            <label key={control.name} className="control">
              <span className="control-name">{control.name}</span>
              <input type="range" min={0} max={STEPS} step={1} value={Math.round(control.normalised * STEPS)}
                disabled={control.problem !== ''}
                onChange={(event) => onControl(control.name, Number(event.target.value) / STEPS)} />
              <output className="control-value">{control.problem || control.text}</output>
            </label>
          ))}
        </section>
      )}
    </main>
  );
}
