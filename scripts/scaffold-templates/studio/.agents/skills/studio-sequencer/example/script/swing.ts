/**
 * Plays every second step late. `percent` is how much of each pair of steps the first one takes: 50 is straight, 67 is
 * a triplet feel and 75 is as far as it usefully goes. Swing a pattern before it is looped.
 */
export function swing<Event extends { beat: number }>(pattern: readonly Event[], percent: number, stepLength = 0.25): Event[] {
  const late = ((percent - 50) / 50) * stepLength;
  return pattern.map(event => (Math.round(event.beat / stepLength) % 2 === 1 ? { ...event, beat: event.beat + late } : event));
}
