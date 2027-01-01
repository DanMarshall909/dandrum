import { publish, type Hooks, type MidiMessage } from '@dandrum/studio';

/** The test sound: where each note starts in beats from Play, and which it is. */
const phrase = [[0, 60], [0.5, 64], [1, 67], [1.5, 72]] as const;

/** What the page shows that the host does not know by itself. */
export interface Shown {
  /** The last message of each MIDI input, by the input's name. */
  messages: Record<string, readonly number[]>;
}

const shown: Shown = { messages: {} };

export const hooks: Hooks = {
  span: ({ from, to }) =>
    phrase
      .filter(([beat]) => from <= beat && beat < to)
      .map(([beat, note]) => ({ track: 'test', beat, note, velocity: 0.8, length: 0.25 })),

  midi: ({ input, bytes }: MidiMessage) => {
    shown.messages[input] = bytes;
    publish(shown);
  },
};
