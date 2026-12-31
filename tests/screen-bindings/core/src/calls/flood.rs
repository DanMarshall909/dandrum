use crate::bindings::{FloodArgs, FloodReply, LevelChangedEvent, RaiseError, raise_level_changed};

/// Raises `times` level events, each with its own level, and says how many the queue took and how many it refused.
pub fn flood(args: FloodArgs) -> FloodReply {
    let mut reply = FloodReply { queued: 0, refused: 0 };
    for index in 0..args.times {
        match raise_level_changed(LevelChangedEvent { level: f64::from(index % 1000) / 1000.0 }) {
            Ok(()) => reply.queued += 1,
            Err(RaiseError::QueueFull) => reply.refused += 1,
            Err(RaiseError::NotAsDeclared) => unreachable!("every level is from 0 to 1"),
        }
    }
    reply
}
