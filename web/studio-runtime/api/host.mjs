// What the API and the thread that runs a script agree on.

/** Where the function that passes a call on to the host is kept. */
export const hostKey = Symbol.for('dandrum.studio.host');
export const hookNames = ['span', 'midi', 'requests', 'value', 'data', 'song', 'start', 'stop'];
