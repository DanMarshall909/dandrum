use crate::bindings::{
    EverythingHappenedEvent, LevelChangedEvent, RaiseBadlyArgs, RaiseBadlyReply, RaiseError, raise_everything_happened,
    raise_level_changed,
};

/// Raises an event that breaks its declaration in the way asked, and says whether it was refused for that:
/// 0 a level above its range, 1 a level that is not a number, 2 a label too long, 3 a label holding a zero byte,
/// 4 a level below its range, 5 a ratio that is infinite.
pub fn raise_badly(args: RaiseBadlyArgs) -> RaiseBadlyReply {
    let everything = |ratio: f64, label: &str| {
        raise_everything_happened(EverythingHappenedEvent { flag: true, count: 0, ratio, label: label.to_owned() })
    };
    let raised = match args.how {
        0 => raise_level_changed(LevelChangedEvent { level: 1.5 }),
        1 => raise_level_changed(LevelChangedEvent { level: f64::NAN }),
        2 => everything(0.0, "seventeen bytes!!"),
        3 => everything(0.0, "a\0b"),
        4 => raise_level_changed(LevelChangedEvent { level: -0.5 }),
        _ => everything(f64::INFINITY, ""),
    };
    RaiseBadlyReply { refused: raised == Err(RaiseError::NotAsDeclared) }
}
