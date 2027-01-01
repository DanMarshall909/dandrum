import { createRoot } from 'react-dom/client';
import { play, request, stop, useStudio } from '@dandrum/studio/page';
import type { Song } from '../../script/main.ts';

const stepsPerBeat = 4;

function Sequencer() {
  const { script: song, host } = useStudio<Song>();
  if (!song || !host) return null;
  const { isPlaying, beat } = host.transport;
  return (
    <main style={{ font: '15px system-ui', padding: 24 }}>
      <p>
        <button onClick={play}>Play</button> <button onClick={stop}>Stop</button>{' '}
        <label>
          Tempo{' '}
          <input type="number" min={20} max={300} value={song.tempo} onChange={event => request('tempo', event.target.valueAsNumber || song.tempo)} />
        </label>
      </p>
      {Object.entries(song.rows).map(([row, marks]) => (
        <div key={row} style={{ display: 'flex', gap: 4, marginBottom: 4 }}>
          <span style={{ width: 60 }}>{row}</span>
          {[...marks].map((mark, step) => {
            const isNow = isPlaying && Math.floor(beat * stepsPerBeat) % marks.length === step;
            return (
              <button
                key={step}
                aria-label={`${row} ${step + 1}`}
                aria-pressed={mark !== '.'}
                onClick={() => request('toggle', { row, step })}
                style={{ width: 32, height: 32, border: isNow ? '2px solid #222' : '2px solid #ccc', background: mark === '.' ? '#fff' : mark === 'X' ? '#d9480f' : '#ffa94d' }}
              />
            );
          })}
        </div>
      ))}
    </main>
  );
}

createRoot(document.getElementById('root')!).render(<Sequencer />);
