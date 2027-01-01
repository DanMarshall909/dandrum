// What a studio's script and pages import as `@dandrum/studio`.

/** The version of this API. It changes when something a studio uses does. */
export const apiVersion = 1;

/** A stretch of time in beats: from `from` up to, and not including, `to`. */
export interface Span {
  readonly from: number;
  readonly to: number;
}

/** A note on a track. `beat` and `length` are in beats, `note` is a MIDI note and `velocity` is from 0 to 1. */
export interface Note {
  track: string;
  beat: number;
  note: number;
  velocity: number;
  length: number;
}

/** What a script does, as functions that the host calls. One that is left out does nothing. */
export interface Hooks {
  /** The events of a span of beats. The host asks a little ahead of what is heard. */
  span?(span: Span): Note[];
}

/** Marks an object as a studio's script: `export default studio({ … })`. */
export function studio(hooks: Hooks): Hooks {
  return hooks;
}
