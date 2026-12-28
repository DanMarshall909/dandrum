## Decisions

1. **Convert patches instead of retuning them.** Both curves are 20 Hz × ratio^control, so multiplying a control by
   ln 400 / ln 1000 gives exactly the old frequency, and a signal can be converted by one scale.
2. **Scale at the filter in the TB-303 patch.** Its public controls keep their ranges and defaults, so presets, host
   automation and the plugin's knobs keep their meaning. The cost is one control-rate module.
3. **Keep the default at 400 Hz.** Several drum patches leave `cutoff` unset and rely on it.
4. **Values above 1.0 are still not clamped.** The TB-303's accent and envelope can add up to more than 1.0. Each
   algorithm limits itself to what the sample rate allows.
5. **The Moog ladder is fully open from a sixth of the sample rate** (8 kHz at 48 kHz). Its stage coefficient,
   2 sin(π f / fs), reaches 1 there and each stage passes its input unchanged. Beyond it the stages amplify, and the
   feedback locks into a full-scale oscillation at the Nyquist frequency. The coefficient is capped at 1, and the
   feedback is kept at or below 0.9 of the gain that sustains a Nyquist oscillation. That starts at about 7.1 kHz at
   48 kHz with full resonance; below it nothing changes. So a Moog filter does not get a resonant peak between 8 and
   20 kHz at 48 kHz, and an open one is level only at low resonance. With resonance above about 0.45 it favours treble:
   quiet signals are 5.6 dB down at 1 kHz and 2.7 dB up at 18 kHz. A resonant peak up there needs a different ladder, which would change every patch that uses this one.

## Alternatives

- **Declare `cutoff` in Hz.** Clearer to read, but modulation would no longer be even in pitch and every patch would
  need more than a scale.
