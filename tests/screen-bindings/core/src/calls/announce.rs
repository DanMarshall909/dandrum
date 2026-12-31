use crate::bindings::{AnnounceArgs, EverythingHappenedEvent, LevelChangedEvent, raise_everything_happened, raise_level_changed, raise_ticked};

/// Raises three events in a known order: a tick, the values it was given, and a level only Rust chose.
pub fn announce(args: AnnounceArgs) {
    let raised = raise_ticked()
        .and(raise_everything_happened(EverythingHappenedEvent {
            flag: args.flag,
            count: args.count,
            ratio: args.ratio,
            label: args.label.to_owned(),
        }))
        .and(raise_level_changed(LevelChangedEvent { level: 0.25 }));
    assert!(raised.is_ok(), "the queue had room for three events");
}
