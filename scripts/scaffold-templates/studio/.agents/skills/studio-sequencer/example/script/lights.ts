import type { Message } from '@dandrum/studio';

const noteOn = 0x90;
const noteOff = 0x80;
const bright = 127;

/** The note of the pad that shows a step. Look it up in your controller's manual; this is right for many 4 by 4 pads. */
export const padOf = (step: number): number => 36 + step;

/** A row of pads that follows the playing step: its pad is lit, and the one before it goes dark. Loop it as any pattern. */
export function lights(output: string, count: number, stepLength = 0.25): Message[] {
  return Array.from({ length: count }, (_, step) => [
    { output, beat: step * stepLength, bytes: [noteOff, padOf((step + count - 1) % count), 0] },
    { output, beat: step * stepLength, bytes: [noteOn, padOf(step), bright] },
  ]).flat();
}

/** What turns a step's pad off at once. */
export const dark = (step: number): number[] => [noteOff, padOf(step), 0];
