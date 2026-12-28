## Decisions

1. **Convert patches instead of retuning them.** Both curves are 20 Hz × ratio^control, so multiplying a control by
   ln 400 / ln 1000 gives exactly the old frequency, and a signal can be converted by one scale.
2. **Scale at the filter in the TB-303 patch.** Its public controls keep their ranges and defaults, so presets, host
   automation and the plugin's knobs keep their meaning. The cost is one control-rate module.
3. **Keep the default at 400 Hz.** Several drum patches leave `cutoff` unset and rely on it.
4. **Values above 1.0 are still not clamped.** The TB-303's accent and envelope can add up to more than 1.0, and each
   algorithm already limits itself below the Nyquist frequency.

## Alternatives

- **Declare `cutoff` in Hz.** Clearer to read, but modulation would no longer be even in pitch and every patch would
  need more than a scale.
