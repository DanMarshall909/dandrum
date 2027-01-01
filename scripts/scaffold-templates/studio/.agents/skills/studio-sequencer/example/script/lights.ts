import type { Message } from '@dandrum/studio';

const noteOff = 0x80;

/** How one kind of controller is told to light a pad. */
export interface Pads {
  /** The note of the pad that shows a step, where step 0 is the first. */
  note: (step: number) => number;
  /** The first byte that lights a pad: a note-on, on the channel that the controller listens to. */
  on: number;
  /** The velocity, which most controllers with coloured pads take as a colour. */
  colour: number;
}

/** Starting points from common knowledge. Check yours against its manual, and with your eyes. */
export const controllers = {
  /** 4 by 4 pads that count up from note 36. */
  fourByFour: { note: step => 36 + step, on: 0x90, colour: 127 },
  /** A Launchpad with an X on its name or "MK3", in Programmer mode: the two top rows. */
  launchpad: { note: step => 81 + (step % 8) - 10 * Math.floor(step / 8), on: 0x90, colour: 21 },
  /** The first APC mini: the two bottom rows, as notes count up from the bottom left. 1 is green, 3 red and 5 yellow. */
  apcMini: { note: step => 8 + (step % 8) - 8 * Math.floor(step / 8), on: 0x90, colour: 1 },
  /** The APC mini mk2: the same pads. The channel, here 7, is the brightness. */
  apcMiniMk2: { note: step => 8 + (step % 8) - 8 * Math.floor(step / 8), on: 0x96, colour: 21 },
} satisfies Record<string, Pads>;

/** What turns a step's pad off at once. */
export const dark = (pads: Pads, step: number): number[] => [noteOff, pads.note(step), 0];

/** Pads that follow the playing step: its pad is lit, and the one before it goes dark. Loop it as any pattern. */
export function lights(output: string, pads: Pads, count: number, stepLength = 0.25): Message[] {
  return Array.from({ length: count }, (_, step) => [
    { output, beat: step * stepLength, bytes: dark(pads, (step + count - 1) % count) },
    { output, beat: step * stepLength, bytes: [pads.on, pads.note(step), pads.colour] },
  ]).flat();
}
