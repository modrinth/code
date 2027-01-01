#![allow(
    dead_code,
    unused_imports,
    reason = "some items are unused on some platforms"
)]

mod argument;
mod path;
#[cfg(unix)]
mod raw_string_vec;

pub use argument::SandboxArg;
#[cfg(unix)]
pub use path::resolve_and_process_link;
pub use path::resolve_path;
#[cfg(windows)]
pub use path::to_wide;
#[cfg(unix)]
pub use raw_string_vec::RawStringVec;
