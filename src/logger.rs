// SPDX-License-Identifier: BSD-2-Clause
// Copyright jdknight

use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;

/// Flag to track if running in a verbose mode (default off).
static VERBOSE_FLAG: AtomicBool = AtomicBool::new(false);

/// Check if running in a verbose mode.
///
/// Returns whether or not this utility is running in a verbose mode.
///
/// ```
/// mod logger;
/// ```
/// ```
/// if logger::is_verbose() {
///     println!("We are running in a verbose mode.");
/// }
/// ```
#[inline]
pub fn is_verbose() -> bool {
    VERBOSE_FLAG.load(Ordering::Relaxed)
}

/// Configure if running in a verbose mode.
///
/// Allows a caller to trigger the running state in a verbose mode.
///
/// ```
/// mod logger;
/// ```
/// ```
/// logger::set_verbose(true);
/// ```
pub fn set_verbose(enabled: bool) {
    VERBOSE_FLAG.store(enabled, Ordering::Relaxed);
}

/// Print a message if running in a verbose mode.
///
/// Defines a macro which a `verbose` call can be used to print verbose
/// messages. By default, messages are not printed until `set_verbose` is
/// configured to enable them.
///
/// ```
/// use crate::logger::verbose;
/// ```
/// ```
/// verbose!("The value is {}.", 30);
/// ```
#[macro_export]
macro_rules! verbose {
    ($($arg:tt)*) => {
        if $crate::logger::is_verbose() {
            eprintln!("(verbose) {}", format_args!($($arg)*));
        }
    };
}

pub(crate) use verbose;
