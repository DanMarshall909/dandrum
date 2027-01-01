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

/** A message to a MIDI output, such as a light on a controller, sent when the beat is played. `bytes` are one to three. */
export interface Message {
  output: string;
  beat: number;
  bytes: readonly number[];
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
  span?(span: Span): Answer<Array<Note | Change | Message>>;
  /** A message came from a MIDI input. Keys play the live track without this. */
  midi?(message: MidiMessage): Answer<void>;
  /** What pages can ask for, by name. A page is given the answer. */
  requests?: Record<string, (value: Plain) => Answer<Plain>>;
  /** A value that `studio.yaml` binds to a knob or a pad changed. */
  value?(name: string, value: number): Answer<void>;
  /**
   * A data file of the instrument or the open song was saved by something other than the script. It has the name that
   * `readData` takes, and no data if the file was deleted. The host then asks again for what is to come.
   */
  data?(name: string, data: Plain | undefined): Answer<void>;
  /** Another song was opened: read its data here. The host then asks again for what is to come. */
  song?(name: string): Answer<void>;
  /** The transport starts. The first span is asked for after this. */
  start?(): Answer<void>;
  /** The transport stops. */
  stop?(): Answer<void>;
  /** An audio or MIDI device came, went or changed. */
  devices?(devices: Devices): Answer<void>;
}

/** What the host holds: every page is shown it, and the script reads it with `host()`. */
export interface HostState {
  readonly apiVersion: number;
  readonly title: string;
  /** The open song, and all that the studio has. */
  readonly song: string;
  readonly songs: readonly string[];
  readonly transport: {
    readonly isPlaying: boolean;
    /** The beat that is heard, counted from Play. */
    readonly beat: number;
    readonly tempo: number;
    /** How many notes started late since Play. */
    readonly lateNotes: number;
  };
  readonly tracks: Readonly<Record<string, Track>>;
  /** What `studio.yaml` binds to a named value, by that name. One is not there until its knob or pad was first moved. */
  readonly values: Readonly<Record<string, number | undefined>>;
  /** The pages of `studio.yaml`'s windows. */
  readonly windows: readonly string[];
  readonly devices: Devices;
}

export interface Track {
  readonly level: number;
  /** Whether a binding mutes it. */
  readonly isMuted: boolean;
  /** What each control of its patch is at. */
  readonly controls: Readonly<Record<string, number>>;
}

export interface Devices {
  /** The audio device that is open, or null and why in `problem`. */
  readonly audio: { readonly name: string; readonly sampleRate: number; readonly blockSize: number } | null;
  readonly problem: string | null;
  /** How loud the audio input is, from 0 to 1. */
  readonly inputLevel: number;
  readonly midiInputs: readonly string[];
  readonly midiOutputs: readonly string[];
}

/** Marks an object as a studio's script: `export default studio({ … })`. */
export function studio(hooks: Hooks): Hooks {
  return hooks;
}

interface Link {
  ask(name: string, ...args: unknown[]): void;
  state(): HostState;
  random(): number;
  read(name: string): Plain;
  write(name: string, data: Plain): void;
}

function link(name: string): Link {
  const found = (globalThis as Record<symbol, unknown>)[hostKey] as Link | undefined;
  if (!found) throw new Error(`${name}() is for the studio's script. A page imports "@dandrum/studio/page" instead.`);
  return found;
}

const ask = (name: string, ...args: unknown[]): void => link(name).ask(name, ...args);

/** A number from 0 up to 1. Use it and not `Math.random`, so that a render of the studio is the same each time. */
export const random = (): number => link('random').random();
/** What the host holds, as of a moment ago. */
export const host = (): HostState => link('host').state();
/** Shows `state` to every open page, and to each that opens later. It is plain data: what JSON can hold. */
export const publish = (state: Plain): void => ask('publish', state);
/**
 * What a data file of the open song holds, such as `readData('steps')`, or undefined if there is none yet. A name that
 * begins with `data/` is the instrument's own and the same for every song: `readData('data/settings')`.
 */
export const readData = <T = Plain>(name: string): T | undefined => link('readData').read(name);
/** Replaces a data file, named as for `readData`, by plain data: what JSON can hold. */
export const writeData = (name: string, data: Plain): void => link('writeData').write(name, data);
/**
 * Sends a MIDI message at once to one of `host().devices.midiOutputs`, such as `sendMidi('Launchpad', [0x90, 60, 127])`.
 * Give a `Message` from the span hook to send it in time.
 */
export const sendMidi = (output: string, bytes: readonly number[]): void => ask('sendMidi', output, bytes);
/** Opens one of the studio's songs. The `song` hook is called, and the transport goes on. */
export const openSong = (name: string): void => ask('openSong', name);
/** Makes a song with no data yet and opens it. */
export const newSong = (name: string): void => ask('newSong', name);
/** Makes a version of the whole studio to come back to. Without a message, the version lists the files that changed. */
export const save = (message = ''): void => ask('save', message);
/** Moves a control of a track's patch at once. Give a `Change` from the span hook to move it in time. */
export const setControl = (track: string, control: string, value: number): void => ask('setControl', track, control, value);
/** Opens a window of `studio.yaml` by its page's name, or brings it to the front. */
export const openWindow = (page: string): void => ask('openWindow', page);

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
