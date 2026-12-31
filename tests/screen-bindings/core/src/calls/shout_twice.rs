use crate::bindings::{ShoutTwiceArgs, ShoutTwiceReply};

/// Work only Rust does, so that an answer proves the call arrived: the word twice in capitals, and twice the number.
pub fn shout_twice(args: ShoutTwiceArgs) -> ShoutTwiceReply {
    crate::count_call();
    ShoutTwiceReply { shout: args.word.to_uppercase().repeat(2), doubled: args.times * 2 }
}
