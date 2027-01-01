// What the API and the thread that runs a script agree on.

/** Where a script's link to the host is kept: `ask(name, ...args)`, `state()` and `random()`. */
export const hostKey = Symbol.for('dandrum.studio.host');
export const hookNames = ['span', 'midi', 'requests', 'value', 'data', 'song', 'start', 'stop', 'devices'];
