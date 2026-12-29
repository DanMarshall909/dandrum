## Decisions

1. **A source, not a value, means "sidechain".** Whether a module or the host feeds an input is known when the graph is
   prepared, so 0.0 can be a level like any other. An unfed input keeps its rule: a non-zero default is used as the
   level. `poly` forwards every voice input, so a voice records which of its ports nothing outside feeds.
2. **The dry signal comes from the processor's own input buffer.** It already holds the last `fft_size` samples, so the
   delay needs no second buffer.
3. **Refuse a bad `fft_size` rather than round it.** Rounding would change the module's latency without telling anyone.
4. **Clean filter inputs where they enter.** One place covers all algorithms, and matches how ranged control inputs treat
   non-finite values. `cutoff`, `resonance` and `gain` of `filter` declare no range, so that rule did not reach them.
5. **Refuse only empty definitions.** One with modules, or a script, replaces a built-in as before.
6. **The C function inventory records today's functions.** The old test compared two frozen files with each other. A
   second test compares the parameter counts of the C++ header, which the linker cannot check. Types are not compared
   across languages.

## Not in this change

Held on #62 because they change how an existing patch sounds: the biquad structure, pitch and velocity after note-off,
Moog self-oscillation, retirement of released voices, and defaults of stereo control inputs.
