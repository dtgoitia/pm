//! Where `pm` looks for tickets (PDR-0001).

use std::env;
use std::path::PathBuf;

/// The root directory: `PM_ROOT_DIR` when set and non-empty, otherwise the current directory.
///
/// Panics if `PM_ROOT_DIR` is unset and the current directory can't be read.
pub fn root_dir() -> PathBuf {
    match env::var_os("PM_ROOT_DIR") {
        Some(dir) if !dir.is_empty() => PathBuf::from(dir),
        _ => env::current_dir().expect("the current directory can't be read"),
    }
}
