export interface Section<Event> {
  /** What plays, counted from the section's first beat. */
  pattern: readonly Event[];
  /** How long the pattern is, in beats, and how many times it plays. */
  length: number;
  times: number;
}

/**
 * Lays sections end to end as one long pattern. Loop it to play the song round and round:
 * `loop(span, song.length, song.pattern)`.
 */
export function songOrder<Event extends { beat: number }>(sections: readonly Section<Event>[]): { pattern: Event[]; length: number } {
  const pattern: Event[] = [];
  let start = 0;
  for (const section of sections)
    for (let time = 0; time < section.times; time++) {
      pattern.push(...section.pattern.map(event => ({ ...event, beat: start + event.beat })));
      start += section.length;
    }
  return { pattern, length: start };
}
