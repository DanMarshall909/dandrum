export interface Hit {
  beat: number;
  velocity: number;
}

/** A row of steps as text: `x` plays, `X` plays harder and `.` rests. A step is a sixteenth note, a quarter of a beat. */
export function steps(row: string, stepLength = 0.25): Hit[] {
  const velocities: Record<string, number> = { x: 0.7, X: 1 };
  return [...row].flatMap((mark, step) => (velocities[mark] ? [{ beat: step * stepLength, velocity: velocities[mark] }] : []));
}
