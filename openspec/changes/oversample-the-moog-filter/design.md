## Decisions

- **A setting per filter, off by default.** It doubles the cost, and most sounds do not need it. Synths offer it as a
  quality setting too.
- **The whole filter is oversampled, adjustments included**, so saturation at its input and output gains as well.
- **Elliptic half-band converters of all-pass sections.** They cost little and delay the lows by about 3 samples in all. A
  linear-phase filter would delay everything by many more, which a filter played live should not. The price is that
  frequencies near 20 kHz arrive later than the lows: by about 8 samples at 48 kHz, and 15 at 44.1 kHz.
- **Other algorithms refuse 2.** They are linear, so they have no harmonics that could fold back.

## Limits

- Hard clipping still folds its highest harmonics, 41 dB lower than without oversampling in the test.
- An adjustment can no longer be named `oversampling`, because settings and control inputs share their names.
- The short delay is not reported or compensated. Mixing the filter's output with its input colours the highs.
