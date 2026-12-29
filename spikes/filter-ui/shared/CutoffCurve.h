#pragma once
#include <cmath>
namespace filter_spike {
// The engine's cutoff control spans 20 Hz to 20 kHz, evenly in pitch.
inline constexpr double lowestCutoffHz = 20.0;
inline constexpr double highestCutoffHz = 20000.0;
inline double cutoffControl(double hz) {
    return std::log(hz/lowestCutoffHz)/std::log(highestCutoffHz/lowestCutoffHz);
}
inline double cutoffHz(double control) {
    return lowestCutoffHz*std::pow(highestCutoffHz/lowestCutoffHz, control);
}
}
