// What this page and its host say to each other. The host's side is
// `src/groovebox/GrooveboxScreen.h`; `tests/contract.test.mjs` keeps the names equal.
// The note calls are the ones every Dandrum page makes (see `web/tb303/src/note-audition.mjs`).

export const NOTE_ON_CALL = 'noteOn';
export const NOTE_OFF_CALL = 'noteOff';
export const NOTE_HEARTBEAT_CALL = 'noteHeartbeat';
export const STATE_CALL = 'getGrooveboxState';
export const STATE_CHANGED_EVENT = 'grooveboxStateChanged';
/** The `groovebox` number of a state this page understands. */
export const STATE_VERSION = 1;
/** The host ends a page's notes after 2000 ms of silence; a heartbeat each second keeps them. */
export const HEARTBEAT_MS = 1000;
export const LOUDEST_VELOCITY = 127;

/** The groovebox's state, or null for anything this page does not understand. */
export function readState(value) {
  if (value === null || typeof value !== 'object' || value.groovebox !== STATE_VERSION) return null;
  const { track, playing, recording } = value;
  if (!Number.isInteger(track) || track < 1 || typeof playing !== 'boolean' || typeof recording !== 'boolean')
    return null;
  return { track, playing, recording };
}
