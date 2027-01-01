import type { Span } from '@dandrum/studio';

/**
 * The events of a pattern that repeats every `length` beats, for the span the host asks for. Work out the pattern
 * once from beat 0 and let this place it: whatever the spans, each event is given exactly once. An event may lie a
 * little before or after the pattern, as one that is played ahead of the beat does.
 */
export function loop<Event extends { beat: number }>({ from, to }: Span, length: number, pattern: readonly Event[]): Event[] {
  const beats = pattern.map(event => event.beat);
  const earliest = Math.min(0, ...beats);
  const latest = Math.max(0, ...beats);
  const found: Event[] = [];
  for (let round = Math.max(0, Math.floor((from - latest) / length)); round * length + earliest < to; round++)
    for (const event of pattern) {
      const beat = round * length + event.beat;
      if (beat >= from && beat < to) found.push({ ...event, beat });
    }
  return found;
}
