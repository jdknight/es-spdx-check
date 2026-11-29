// SPDX-License-Identifier: BSD-2-Clause
// Copyright jdknight

mod defs;
mod engine;
mod logger;
mod options;
mod process;
mod spdx;
mod util;

use crate::defs::DEFAULT_EXCLUDE_DIR_ENTIRE_LIST;
use crate::defs::DEFAULT_EXCLUDE_DIR_PREFIX_LIST;
use crate::defs::DEFAULT_EXCLUDE_DIR_SUFFIX_LIST;
use crate::defs::DEFAULT_TARGET_EXTENSIONS;
use crate::defs::DEFAULT_TARGET_NAMES;
use crate::defs::DEFAULT_WORKERS;
use crate::defs::ESSPDX_IGNORE_FILENAME;
use crate::defs::ESSPDX_PKG_NAME;
use crate::defs::ESSPDX_TARGETS_FILENAME;
use crate::defs::ESSPDX_VERSION;
use crate::engine::EsSpdxCheck;
use crate::options::EsSpdxOptions;
use crate::options::compile_file_targets;
use crate::options::compile_ignore_patterns;
use crate::spdx::SPDX_LICENSE_VERSION;
use crate::util::format_path as POSIX;
use crate::util::normalize_dirname;
use crate::util::parse_exclude_pattern;
use std::collections::VecDeque;
use std::env;
use std::ffi::OsStr;
use std::ffi::OsString;
use std::num::NonZeroUsize;
use std::path::PathBuf;
use std::process::ExitCode;

/// Mainline for this utility.
fn main() -> ExitCode {
    // Build the initial options to prepare.
    let mut opts = EsSpdxOptions::new();

    // Holds a list of patterns provided from command line to drop.
    let mut cli_patterns_drop = VecDeque::new();

    // Holds a list of patterns provided from command line to add.
    let mut cli_patterns_plus = VecDeque::new();

    // Holds a list of patterns provided from an ignore file.
    let mut ignore_file_patterns = VecDeque::new();

    // Holds a list of targets provided from a target file.
    let mut target_entries = VecDeque::new();

    // Flag if operating in a mode where we output default ignore list.
    let mut gen_ignore = false;

    // Flag if operating in a mode where we output default targets list.
    let mut gen_targets = false;

    // Tracking the target directory we are processing.
    let mut target: Option<PathBuf> = None;

    // Tracking the number of workers to use when processing files.
    let mut workers: Option<NonZeroUsize> = None;

    // Argument processing.
    let mut args = env::args_os().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--exclude" | "-e") => {
                let val = args.next().unwrap_or_else(|| {
                    eprintln!(
                        "Option '{}' requires a directory name.",
                        arg.to_string_lossy()
                    );

                    std::process::exit(2);
                });

                if let Some(pattern) =
                    normalize_dirname(val).and_then(parse_exclude_pattern)
                {
                    cli_patterns_plus.push_back(pattern);
                }
            }
            Some(s) if s.starts_with("--exclude=") => {
                let val = OsString::from(&s["--exclude=".len()..]);

                if let Some(pattern) =
                    normalize_dirname(val).and_then(parse_exclude_pattern)
                {
                    cli_patterns_plus.push_back(pattern);
                }
            }
            Some("--generate-ignore") => {
                gen_ignore = true;
            }
            Some("--generate-targets") => {
                gen_targets = true;
            }
            Some("--help" | "-h") => {
                print_help();
                return ExitCode::SUCCESS;
            }
            Some("--include" | "-i") => {
                let val = args.next().unwrap_or_else(|| {
                    eprintln!(
                        "Option '{}' requires a directory name.",
                        arg.to_string_lossy()
                    );
                    std::process::exit(2);
                });

                if let Some(pattern) =
                    normalize_dirname(val).and_then(parse_exclude_pattern)
                {
                    cli_patterns_drop.push_back(pattern);
                }
            }
            Some(s) if s.starts_with("--include=") => {
                let val = OsString::from(&s["--include=".len()..]);

                if let Some(pattern) =
                    normalize_dirname(val).and_then(parse_exclude_pattern)
                {
                    cli_patterns_drop.push_back(pattern);
                }
            }
            Some("--verbose" | "-v") => {
                logger::set_verbose(true);
            }
            Some("--version" | "-V") => {
                println!(
                    "{} {} (spdx {})",
                    ESSPDX_PKG_NAME, ESSPDX_VERSION, SPDX_LICENSE_VERSION,
                );
                return ExitCode::SUCCESS;
            }
            Some("--workers" | "-w") => {
                let val = args.next().unwrap_or_else(|| {
                    eprintln!(
                        "Option '{}' requires a positive integer.",
                        arg.to_string_lossy()
                    );
                    std::process::exit(2);
                });
                workers =
                    Some(parse_positive_usize(&val, &arg.to_string_lossy()));
            }
            Some(s) if s.starts_with("--workers=") => {
                let raw = &s["--workers=".len()..];
                workers =
                    Some(parse_positive_usize(OsStr::new(raw), "--workers"));
            }
            Some(s) if s.starts_with('-') => {
                eprintln!(
                    "Unknown option: {s}\nTry '--help' for more information."
                );
                std::process::exit(2);
            }
            _ => {
                if target.is_some() {
                    eprintln!(
                        "Unexpected extra argument: {}",
                        arg.to_string_lossy()
                    );
                    std::process::exit(2);
                }
                target = Some(PathBuf::from(arg));
            }
        }
    }

    // If asked to generate an default/complete ignore list, cycle through the
    // default options and write each entry to the standard output stream
    // (which users can pipe to a file).
    if gen_ignore {
        let mut sorted: Vec<String> = DEFAULT_EXCLUDE_DIR_ENTIRE_LIST
            .iter()
            .map(|&s| s.to_owned())
            .chain(
                DEFAULT_EXCLUDE_DIR_PREFIX_LIST
                    .iter()
                    .map(|s| format!("{s}*")),
            )
            .chain(
                DEFAULT_EXCLUDE_DIR_SUFFIX_LIST
                    .iter()
                    .map(|s| format!("*{s}")),
            )
            .collect();
        sorted.sort_unstable();

        for name in &sorted {
            println!("{name}");
        }

        return ExitCode::SUCCESS;
    }

    // If asked to generate an default/complete target list, cycle through the
    // default options and write each entry to the standard output stream
    // (which users can pipe to a file).
    if gen_targets {
        let mut sorted: Vec<String> = DEFAULT_TARGET_NAMES
            .iter()
            .map(|&s| s.to_owned())
            .chain(DEFAULT_TARGET_EXTENSIONS.iter().map(|s| format!(".{s}")))
            .collect();
        sorted.sort_unstable();

        for name in &sorted {
            println!("{name}");
        }

        return ExitCode::SUCCESS;
    }

    // Determine the target directory to process. If one was not provided, this
    // will utilize the current working directory.
    let target = target.unwrap_or_else(|| PathBuf::from("."));

    if !target.is_dir() {
        eprintln!("target directory does not exist: {}", POSIX(target));
        std::process::exit(2);
    }

    // Load ignore configuration (if any).
    let ignore_cfg = target.join(ESSPDX_IGNORE_FILENAME);
    if ignore_cfg.is_file() {
        verbose!("detected ignore file: {}", POSIX(&ignore_cfg));
        ignore_file_patterns = compile_ignore_patterns(&ignore_cfg);
    }

    // Load targets configuration (if any).
    let target_cfg = target.join(ESSPDX_TARGETS_FILENAME);
    if target_cfg.is_file() {
        verbose!("detected targets file: {}", POSIX(&target_cfg));
        target_entries = compile_file_targets(&target_cfg);
    }

    // Update exclude entries based on the ignore file configuration.
    opts.update_excludes(ignore_file_patterns);

    // Update target entries based on the target configuration.
    opts.update_targets(target_entries);

    // Update options to add or remove certain exclude configurations
    // overridden on the command line.
    opts.add_excludes(cli_patterns_plus);
    opts.remove_excludes(cli_patterns_drop);

    // Determine the number of working threads to use.
    opts.workers = workers.unwrap_or_else(|| {
        std::thread::available_parallelism().unwrap_or(DEFAULT_WORKERS)
    });

    // Additional verbose prints.
    if logger::is_verbose() {
        verbose!("number of worker threads: {}", opts.workers);

        if let Ok(target_abs) = std::path::absolute(&target) {
            verbose!("directory to process: {}", POSIX(target_abs));
        };
    }

    // Prepare and run the check utility.
    let ctx = EsSpdxCheck { opts };

    if ctx.run(target) {
        eprintln!("all checks passed!");

        std::process::ExitCode::SUCCESS
    } else {
        std::process::ExitCode::FAILURE
    }
}

/// Parse a positive integer from an argument.
///
/// This call can be used when argument processing to extract a positive
/// integer value from a string.
///
/// ```
/// let int_value = parse_positive_usize(&val, &arg.to_string_lossy());
/// ```
fn parse_positive_usize(val: &OsStr, flag: &str) -> NonZeroUsize {
    val.to_str()
        .and_then(|s| s.parse::<NonZeroUsize>().ok())
        .unwrap_or_else(|| {
            eprintln!(
                "Option '{}' requires a positive integer (got '{}').",
                flag,
                val.to_string_lossy()
            );
            std::process::exit(2);
        })
}

/// Prints to the output stream help information about this utility.
fn print_help() {
    println!(
        "{}",
        format!(
            r#"
Usage: {ESSPDX_PKG_NAME} [OPTIONS] [DIR]

Arguments:
  [DIR]                 Directory to scan (defaults to working directory)

Options:
  --exclude, -e <dir>   Exclude directories from the scan
  --generate-ignore     Generating the default ".esspdxignore" configuration
  --generate-targets    Generating the default ".esspdxtargets" configuration
  --help, -h            Print help
  --include, -i <dir>   Re-include filtered directories to be scanned
  --verbose, -v         Enable verbose prints
  --version, -V         Print version
  --workers, -w         Configure how many worker threads to use
"#
        )
        .trim()
    );
}
