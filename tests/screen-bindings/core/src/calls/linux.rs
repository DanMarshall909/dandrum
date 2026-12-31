use crate::bindings::{LinuxArgs, LinuxReply};

/// A call and values named with words a C or C++ compiler may predefine as macros, to show such names build.
pub fn linux(args: LinuxArgs) -> LinuxReply {
    LinuxReply { restrict: !args.unix }
}
