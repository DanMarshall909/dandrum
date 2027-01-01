// What a studio's pages import as `@dandrum/studio/page`. A page shows what the host holds and sends requests. It keeps
// nothing that the music depends on, so that it can be closed, reloaded or opened twice while the studio plays.
import { useSyncExternalStore } from 'react';
import type { HostState, Plain } from './index.ts';
import { ask, current, subscribe } from './link.ts';

export { current, request, subscribe, type Shown } from './link.ts';
export { apiVersion, type HostState } from './index.ts';

/** The script's published state and the host's, in a React component that is drawn again when they change. */
export function useStudio<State = Plain>(): { script: State | null; host: HostState | null } {
  return useSyncExternalStore(subscribe, current);
}

/** Plays from beat 0. */
export const play = (): void => ask('play');
/** Fades out and stops. */
export const stop = (): void => ask('stop');
/** In beats per minute, from 20 to 300. */
export const setTempo = (beatsPerMinute: number): void => ask('setTempo', beatsPerMinute);
/** A track's level, from 0 to 1. */
export const setLevel = (track: string, level: number): void => ask('setLevel', track, level);
/** Moves a control of a track's patch at once. Show what the host then says it is, as something else may move it. */
export const setControl = (track: string, control: string, value: number): void => ask('setControl', track, control, value);
/** Opens one of `host.songs`. The transport goes on. */
export const openSong = (name: string): void => ask('openSong', name);
/** Makes a song with no data yet and opens it. */
export const newSong = (name: string): void => ask('newSong', name);
/** Makes a version of the whole studio to come back to. Without a message, the version lists the files that changed. */
export const save = (message = ''): void => ask('save', message);
/** Opens a window of `studio.yaml` by its page's name, or brings it to the front. */
export const openWindow = (page: string): void => ask('openWindow', page);
