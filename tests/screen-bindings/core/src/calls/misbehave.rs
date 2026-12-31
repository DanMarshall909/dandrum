use crate::bindings::{MisbehaveArgs, MisbehaveReply};

/// An implementation that breaks its declaration in the way asked: 0 a level out of range, 1 a name too long,
/// 2 a panic, 3 a name holding a zero byte.
pub fn misbehave(args: MisbehaveArgs) -> MisbehaveReply {
    match args.how {
        0 => MisbehaveReply { level: 2.0, name: "ok".to_owned() },
        1 => MisbehaveReply { level: 0.5, name: "too long".to_owned() },
        3 => MisbehaveReply { level: 0.5, name: "a\0b".to_owned() },
        _ => panic!("the implementation failed on purpose"),
    }
}
