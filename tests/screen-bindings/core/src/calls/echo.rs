use crate::bindings::{EchoArgs, EchoReply};

/// Answers exactly what it was given.
pub fn echo(args: EchoArgs) -> EchoReply {
    crate::count_call();
    EchoReply { flag: args.flag, count: args.count, ratio: args.ratio, label: args.label.to_owned() }
}
