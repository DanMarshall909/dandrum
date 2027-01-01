import { play, stop, useStudio } from '@dandrum/studio/page';
import type { Shown } from './script.ts';

const names: Record<number, string> = { 0x80: 'note off', 0x90: 'note on', 0xa0: 'key pressure', 0xb0: 'control', 0xc0: 'program', 0xd0: 'pressure', 0xe0: 'pitch bend' };

function inWords([status = 0, ...data]: readonly number[]): string {
  const name = names[status & 0xf0];
  return name ? `${name} ${data.join(' ')} on channel ${(status & 0x0f) + 1}` : [status, ...data].join(' ');
}

/** Shows whether the sound, the keyboard and the script are connected. */
function Diagnostics() {
  const { script, host } = useStudio<Shown>();
  if (!host) return null;
  const { transport, devices } = host;
  const { audio, problem, inputLevel, midiInputs } = devices;
  const messages = script?.messages ?? {};
  const inputs = [...new Set([...midiInputs, ...Object.keys(messages)])];
  return (
    <div style={{ font: '15px/1.6 system-ui', padding: 24 }}>
      <h1 style={{ fontSize: 22 }}>{host.title}</h1>
      <p>
        <button onClick={play}>Play the test sound</button> <button onClick={stop}>Stop</button>
      </p>
      <p>
        {transport.isPlaying ? `Playing, beat ${transport.beat.toFixed(1)}` : 'Stopped'} at {transport.tempo} beats per minute.
        Late notes: {transport.lateNotes}
      </p>
      <h2 style={{ fontSize: 17 }}>Audio</h2>
      <p>
        {audio ? `${audio.name}, ${audio.sampleRate} Hz, blocks of ${audio.blockSize}` : `There is no audio output: ${problem}`}
      </p>
      <p>
        Input <meter value={inputLevel} max={1} />
      </p>
      <h2 style={{ fontSize: 17 }}>MIDI inputs</h2>
      {inputs.length === 0 && <p>None is connected.</p>}
      <ul>
        {inputs.map(name => (
          <li key={name}>
            {name}: {messages[name] ? inWords(messages[name]) : 'nothing yet'}
          </li>
        ))}
      </ul>
    </div>
  );
}

export const diagnostics = <Diagnostics />;
