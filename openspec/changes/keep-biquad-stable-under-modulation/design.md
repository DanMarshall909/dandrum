## Decisions

1. **State-variable structure.** The state is the level of two integrators, which means the same at any cutoff, so a
   jump in cutoff adds nothing to what is stored. It is the usual choice in synthesisers for a modulated filter.
2. **Same response.** The cutoff is pre-warped with `tan(pi * f / fs)` and the damping is 1 / Q, which is the bilinear
   transform the previous formulas used. The review measured at most 8.5e-11 between the two, at 20 Hz and 192 kHz.
3. **Ringing fades with a falling resonance.** The high-pass and peaking modes hear the first integrator in proportion to
   1 / Q, so on its own this structure lets ringing from a high Q burst out when Q falls: a high-pass that played at 10
   reached 93, a +24 dB peak 1263. On a fall, the first integrator and the distance of the second from the input shrink
   by the ratio of the two Q values, which is also how the steady levels scale. At a cutoff of 100 Hz the output then
   stays within 1.5 times the highest steady gain of the mode; the review measured up to 1.73 times at other settings.
   The low-pass mode hears only the second integrator and keeps its ringing. Its resonance therefore keeps its level
   under modulation, but one instant fall from 1 to 0 at a cutoff of 20 kHz lets a 20 kHz sine reach 41 at 44.1 kHz and
   28 at 48 kHz, from 10 before. A fall over 1 ms does not, and at 5 kHz the burst is nearly gone.
4. **Cost: resonance modulation weakens high-pass and peaking filters.** Each fall removes ringing, and a rise has to
   build it up again from the input. Boosts and high-passes get quieter, and cuts get shallower. The review measured,
   against the previous filter, for a sine at the cutoff and a resonance swept around 0.5:

   | Filter | Cutoff | Resonance modulation | Change |
   | --- | --- | --- | --- |
   | +24 dB peak | 100 Hz | full range, 5 Hz | -4.0 dB |
   | +24 dB peak | 100 Hz | full range, 20 Hz | -9.5 dB |
   | +24 dB peak | 40 Hz | full range, 20 Hz | -13.5 dB |
   | +24 dB peak | 1 kHz | full range, 20 Hz | -1.9 dB |
   | +24 dB peak | 1 kHz | +-0.2, 440 Hz | -8.9 dB |
   | -12 dB cut | 100 Hz | full range, 20 Hz | +6.0 dB |
   | -24 dB cut | 100 Hz | full range, 20 Hz | +14.1 dB |
   | High-pass | 100 Hz | full range, 20 Hz | -2.1 dB |
   | +24 dB peak | 100 Hz | +-0.2, 440 Hz | about -20 dB |
   | -24 dB cut | 100 Hz | +-0.2, 440 Hz | +20.7 dB |
   | -24 dB cut | 40 Hz | +-0.2, 440 Hz | +23.0 dB |
   | High-pass | 100 Hz | +-0.2, 440 Hz | -14.9 dB |

   With fast enough modulation a peak or cut nearly disappears. For a full sweep at 20 Hz and a cutoff of 100 Hz, deep
   cuts lose as much without any scaling, so that part comes with the structure; slower or shallower modulation loses
   more with it. Scaling the ringing up on a rise as well kept more of the level, but a high-pass then reached 171
   in the random-settings test, whose limit is 50. Whether the cost is acceptable is the
   owner's decision, so the change is held.
5. **Not smoothing the settings instead.** Smoothing would dull fast modulation and only make an overflow rarer.
