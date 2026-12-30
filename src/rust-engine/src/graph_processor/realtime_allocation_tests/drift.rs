//! `drift` through whole patches. The helpers also check that rendering does
//! not allocate, and that reset starts over.

use super::*;

const RATE_HZ: u32 = 1_000;

fn wander(settings: &str) -> Vec<f32> {
    let patch = format!(
        r#"
ports:
  - {{ name: master, direction: output, signal: control, channels: 1, maps_from: probe.value }}
modules:
  - {{ id: probe, type: drift{settings} }}
connections: []
"#
    );
    probe_two_blocks(&patch, RATE_HZ, 512, None, &["master"]).remove(0)
}

fn travel(values: &[f32]) -> f32 {
    values
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).abs())
        .sum()
}

#[test]
fn drift_moves_at_its_rate_and_a_rate_of_0_holds() {
    let held = wander(", defaults: { rate: 0 }");
    assert_eq!(travel(&held), 0.0, "because a rate of 0 stands still");
    assert_ne!(held[0], 0.0, "because it stands at a random value");
    let (slow, fast) = (wander(""), wander(", defaults: { rate: 20 }"));
    assert!(
        0.0 < travel(&slow) && travel(&slow) < 0.2 * travel(&fast),
        "20 values a second should travel much further than the default 0.3, but {} is not far \
         above {}",
        travel(&fast),
        travel(&slow)
    );
}

#[test]
fn the_seed_and_the_variant_pick_another_wander() {
    let usual = wander("");
    assert_eq!(
        usual,
        wander(", static: { seed: 0 }, defaults: { variant: 0 }"),
        "because 0 is the default of both"
    );
    assert_ne!(
        usual,
        wander(", static: { seed: 1 }"),
        "because of the seed"
    );
    let next = wander(", defaults: { variant: 1 }");
    assert_ne!(usual, next, "because of the variant");
    assert_eq!(
        next,
        wander(", defaults: { variant: 1.4 }"),
        "because the variant is rounded to a whole number"
    );
}

#[test]
fn a_stolen_voice_starts_its_drift_over() {
    assert_stolen_voice_restarts(
        RATE_HZ,
        "promote.out",
        r#"    modules:
      - { id: probe, type: drift, defaults: { rate: 20 } }
      - { id: promote, type: control_to_audio }
    connections:
      - { from: probe.value, to: promote.in }"#,
    );
}
