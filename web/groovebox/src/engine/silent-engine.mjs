// The engine behind the pads in an ordinary browser: the same shape, and no sound.
export function createSilentEngine() {
  return {
    silent: true,
    noteOn() {},
    noteOff() {},
    releaseAll() { return Promise.resolve(); },
    onState() { return () => {}; },
    close() {},
  };
}
