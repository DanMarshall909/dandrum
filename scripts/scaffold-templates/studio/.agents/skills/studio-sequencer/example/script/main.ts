import { host, publish, readData, retake, sendMidi, setTempo, studio, writeData, type Change, type Note } from '@dandrum/studio';
import { controllers, dark, lights } from './lights.ts';
import { loop } from './loop.ts';
import { steps } from './steps.ts';
import { swing } from './swing.ts';

const bar = 4; // beats
const stepsPerBar = 16;

/** Each row of the page: the track it plays and the note. */
const rows = {
  kick: { track: 'drums', note: 36 },
  snare: { track: 'drums', note: 38 },
  hat: { track: 'drums', note: 42 },
  bass: { track: 'bass', note: 33 },
};
type Row = keyof typeof rows;

/** What a song keeps in its file `song.yaml`. */
export interface Song {
  tempo: number;
  swing: number;
  rows: Record<Row, string>;
}
const newSong: Song = {
  tempo: 120,
  swing: 50,
  rows: { kick: 'X...x...X...x...', snare: '....X.......X...', hat: 'x.x.x.x.x.x.x.x.', bass: 'X.xxX.xxX.xxX.xx' },
};

let song: Song;
function open() {
  song = { ...newSong, ...readData<Song>('song') };
  setTempo(song.tempo);
  publish(song);
}
function change(changed: Partial<Song>) {
  song = { ...song, ...changed };
  writeData('song', song);
  publish(song);
  retake(0); // what was scheduled is out of date
}
open();

const notes = (): Note[] =>
  Object.entries(rows).flatMap(([row, { track, note }]) =>
    swing(steps(song.rows[row as Row]), song.swing).map(hit => ({ ...hit, track, note, length: 0.2 })),
  );
/** The bass opens over one bar and closes over the next. */
const sweep: Change[] = [
  { track: 'bass', control: 'cutoff', beat: 0, value: 0.7, length: bar },
  { track: 'bass', control: 'cutoff', beat: bar, value: 0.3, length: bar },
];
/** The controller whose pads show the step: part of its name, and its kind. */
const controllerName = 'Launchpad';
const pads = controllers.launchpad;
/** Its whole name, if it is connected. */
const controller = () => host().devices.midiOutputs.find(name => name.includes(controllerName));

export default studio({
  span: span => {
    const output = controller();
    return [
      ...loop(span, bar, notes()),
      ...loop(span, 2 * bar, sweep),
      ...(output ? loop(span, bar, lights(output, pads, stepsPerBar)) : []),
    ];
  },
  stop: () => {
    const output = controller();
    if (output) for (let step = 0; step < stepsPerBar; step++) sendMidi(output, dark(pads, step));
  },
  song: open,
  data: open, // the song's file was edited
  requests: {
    toggle: ({ row, step }: { row: Row; step: number }) => {
      const marks = [...song.rows[row]];
      marks[step] = marks[step] === '.' ? 'x' : '.';
      change({ rows: { ...song.rows, [row]: marks.join('') } });
    },
    tempo: (tempo: number) => {
      setTempo(tempo);
      change({ tempo });
    },
  },
});
