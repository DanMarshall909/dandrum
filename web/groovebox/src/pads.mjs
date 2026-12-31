// The pad screen's rules, free of React and of the browser so that they can be tested alone.
// The groovebox knows none of this: it only receives note messages (see README.md).

export const PAD_COUNT = 16;
export const PADS_PER_ROW = 4;
export const FIRST_NOTE = 36;
export const BANK_STEP = 16;
export const LOWEST_NOTE = 0;
export const HIGHEST_NOTE = 127;
export const QUIETEST = 1;
export const LOUDEST = 127;
/** Used by the computer keys, which cannot say how hard they were hit. */
export const KEY_VELOCITY = 100;
/** The `groovebox` number of a state message this screen understands. */
export const MESSAGE_VERSION = 1;
/** The event names shared with `GrooveboxScreen.h`. */
export const STATE_EVENT = 'grooveboxState';
export const NOTE_EVENT = 'grooveboxNote';
export const READY_EVENT = 'grooveboxReady';

/** Top row first, as on a keyboard; the bottom row holds the lowest pads. */
const KEY_ROWS = ['1234', 'qwer', 'asdf', 'zxcv'];

/** General MIDI percussion names, shown as a hint. The patch decides what a note really plays. */
const DRUM_NAMES = {
  35: 'Kick 2', 36: 'Kick', 37: 'Side stick', 38: 'Snare', 39: 'Clap', 40: 'Snare 2', 41: 'Low floor tom',
  42: 'Closed hat', 43: 'High floor tom', 44: 'Pedal hat', 45: 'Low tom', 46: 'Open hat', 47: 'Low-mid tom',
  48: 'High-mid tom', 49: 'Crash', 50: 'High tom', 51: 'Ride', 52: 'China', 53: 'Ride bell', 54: 'Tambourine',
  55: 'Splash', 56: 'Cowbell', 57: 'Crash 2', 59: 'Ride 2', 60: 'High bongo', 61: 'Low bongo', 62: 'Mute conga',
  63: 'Open conga', 64: 'Low conga', 69: 'Cabasa', 70: 'Maracas', 75: 'Claves', 76: 'High block', 77: 'Low block',
};

export function drumName(note) {
  return DRUM_NAMES[note] ?? '';
}

export function padNotes(firstNote) {
  return Array.from({ length: PAD_COUNT }, (_, pad) => firstNote + pad);
}

/** Rows as drawn, top to bottom. Pad numbers count from 1 at the bottom left. */
export function padRows(firstNote) {
  const pads = padNotes(firstNote).map((note, pad) => ({ pad, number: pad + 1, note, key: keyForPad(pad), name: drumName(note) }));
  const rows = [];
  for (let start = PAD_COUNT - PADS_PER_ROW; start >= 0; start -= PADS_PER_ROW)
    rows.push(pads.slice(start, start + PADS_PER_ROW));
  return rows;
}

export function moveBank(firstNote, direction) {
  const next = firstNote + direction * BANK_STEP;
  return next < LOWEST_NOTE || next + PAD_COUNT - 1 > HIGHEST_NOTE ? firstNote : next;
}

/** `fromTop` is 0 at the pad's top edge and 1 at its bottom edge. */
export function velocityAt(fromTop) {
  if (!Number.isFinite(fromTop)) return KEY_VELOCITY;
  const within = Math.min(1, Math.max(0, fromTop));
  return Math.round(QUIETEST + within * (LOUDEST - QUIETEST));
}

/**
 * The pad of a key, by `KeyboardEvent.code`: which key it is, not what it types. So Shift, caps
 * lock and the keyboard's language change nothing, and a key's release always matches its press.
 */
export function padForCode(code) {
  const named = typeof code === 'string' ? /^(?:Key|Digit)(.)$/.exec(code) : null;
  const letter = named ? named[1].toLowerCase() : '';
  for (let row = 0; letter && row < KEY_ROWS.length; row += 1) {
    const column = KEY_ROWS[row].indexOf(letter);
    if (column >= 0) return (KEY_ROWS.length - 1 - row) * PADS_PER_ROW + column;
  }
  return null;
}

function keyForPad(pad) {
  return KEY_ROWS[KEY_ROWS.length - 1 - Math.floor(pad / PADS_PER_ROW)][pad % PADS_PER_ROW];
}

export function noteMessage(note, velocity, on) {
  return JSON.stringify({ note, velocity, on });
}

/** The groovebox's state, or null for anything this screen does not understand. */
export function readState(text) {
  let message;
  try { message = JSON.parse(text); } catch { return null; }
  if (message === null || typeof message !== 'object' || message.groovebox !== MESSAGE_VERSION) return null;
  const { track, playing, recording } = message;
  if (!Number.isInteger(track) || track < 1 || typeof playing !== 'boolean' || typeof recording !== 'boolean')
    return null;
  return { track, playing, recording };
}

/**
 * Tracks which source (a key, a pointer) holds which note, so that a repeating key plays once,
 * a note lasts until its last holder lets go, and everything can be released at once.
 */
export function createHeldNotes(send) {
  const bySource = new Map();
  const holders = (note) => [...bySource.values()].filter((held) => held === note).length;
  const release = (source) => {
    if (!bySource.has(source)) return;
    const note = bySource.get(source);
    bySource.delete(source);
    if (holders(note) === 0) send(noteMessage(note, 0, false));
  };
  return {
    press(source, note, velocity) {
      if (bySource.has(source)) return;
      const sounding = holders(note) > 0;
      bySource.set(source, note);
      if (!sounding) send(noteMessage(note, velocity, true));
    },
    release,
    releaseAll() { for (const source of [...bySource.keys()]) release(source); },
    notes() { return [...new Set(bySource.values())].sort((a, b) => a - b); },
  };
}
