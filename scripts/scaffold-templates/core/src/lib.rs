//! The Rust of {{title}}: one function for each call its screen makes, in `calls/`, reached through the
//! generated bindings. `./scaffold add call {{name}} <name> ...` declares a call and starts its file; state that
//! calls share belongs in this file.
#[path = "../../generated/bindings.rs"]
pub mod bindings;
