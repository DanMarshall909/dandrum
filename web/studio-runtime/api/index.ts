// What a studio's script and pages import as `@dandrum/studio`.
import { hostKey } from './host.mjs';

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

/** A control of a track's patch moves to a value: as a knob does, or evenly over `length` beats if it is given. */
export interface Change {
  track: string;
  beat: number;
  control: string;
  value: number;
  length?: number;
}

/** A message from a MIDI input. */
export interface MidiMessage {
  readonly input: string;
  readonly bytes: readonly number[];
}

type Answer<T> = T | Promise<T>;
/** Anything that can be written as JSON. */
export type Plain = any;

/**
 * What a script does, as functions that the host calls one at a time. One that is left out does nothing. None is on
 * the audio path: what must answer a hand at once is a binding in `studio.yaml` or an engine script in a patch.
 */
export interface Hooks {
  /**
   * The events of a span of beats. The host asks for every beat once, a little ahead of what is heard. Work out what
   * falls in the span from the beats alone, and not from how often this was called: spans have any length.
   */
  span?(span: Span): Answer<Array<Note | Change>>;
  /** A message came from a MIDI input. Keys play the live track without this. */
  midi?(message: MidiMessage): Answer<void>;
  /** What pages can ask for, by name. A page is given the answer. */
  requests?: Record<string, (value: Plain) => Answer<Plain>>;
  /** A value that `studio.yaml` binds to a knob or a pad changed. */
  value?(name: string, value: number): Answer<void>;
  /** A data file was changed by something other than the script. */
  data?(name: string, data: Plain): Answer<void>;
  /** Another song was opened. */
  song?(name: string): Answer<void>;
  /** The transport starts. The first span is asked for after this. */
  start?(): Answer<void>;
  /** The transport stops. */
  stop?(): Answer<void>;
}

/** Marks an object as a studio's script: `export default studio({ … })`. */
export function studio(hooks: Hooks): Hooks {
  return hooks;
}

function ask(name: string, ...args: unknown[]): void {
  const host = (globalThis as Record<symbol, unknown>)[hostKey] as ((name: string, ...args: unknown[]) => void) | undefined;
  if (!host) throw new Error(`${name}() is for the studio's script. A page sends a request instead.`);
  host(name, ...args);
}

/** Plays from beat 0. */
export const play = (): void => ask('play');
/** Fades out and stops. */
export const stop = (): void => ask('stop');
/** In beats per minute, from 20 to 300. */
export const setTempo = (beatsPerMinute: number): void => ask('setTempo', beatsPerMinute);
/** A track's level, from 0 to 1. */
export const setLevel = (track: string, level: number): void => ask('setLevel', track, level);
/**
 * Takes back what was answered from a beat on, for one track or for all, and has those spans asked for again. Use it when
 * what should play has changed. What already sounds goes on to its end.
 */
export const retake = (fromBeat: number, track?: string): void => ask('retake', fromBeat, track);
