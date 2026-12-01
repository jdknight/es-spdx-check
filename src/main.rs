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
use crate::defs::DEFAULT_EXCLUDE_NAME_ENTIRE_LIST;
use crate::defs::DEFAULT_TARGET_EXTENSIONS;
use crate::defs::DEFAULT_TARGET_NAMES;
use crate::defs::DEFAULT_WORKERS;
use crate::defs::ESSPDX_IGNORE_FILENAME;
use crate::defs::ESSPDX_PKG_NAME;
use crate::defs::ESSPDX_VERSION;
use crate::engine::EsSpdxCheck;
use crate::options::EsSpdxOptions;
use crate::options::compile_patterns;
use crate::spdx::SPDX_LICENSE_VERSION;
use crate::util::format_path as POSIX;
use crate::util::parse_pattern;
use std::collections::VecDeque;
use std::ffi::OsStr;
use std::ffi::OsString;
use std::num::NonZeroUsize;
use std::ops::ControlFlow;
use std::path::PathBuf;
use std::process::ExitCode;

/// Mainline for this utility.
fn main() -> ExitCode {
    let (ctx, target) = match setup(std::env::args_os()) {
        ControlFlow::Continue(rv) => rv,
        ControlFlow::Break(code) => return code,
    };

    if ctx.run(target) {
        eprintln!("all checks passed!");
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// Setup options to be used by this utility. If an error has occurred when
/// attempting to setup, a recommended exit code will be provided.
fn setup<I: IntoIterator<Item = OsString>>(
    args: I,
) -> ControlFlow<ExitCode, (EsSpdxCheck, PathBuf)> {
    // Build the initial options to prepare.
    let mut opts = EsSpdxOptions::new();

    // Holds a list of patterns provided from command line to drop.
    let mut cli_patterns_drop = VecDeque::new();

    // Holds a list of patterns provided from command line to add.
    let mut cli_patterns_plus = VecDeque::new();

    // Holds a list of patterns provided from an ignore file.
    let mut cfg_patterns = VecDeque::new();

    // Flag if operating in a mode where we output default ignore list.
    let mut gen_ignore = false;

    // Flag if showing the resolved configuration.
    let mut show_cfg = false;

    // Tracking the target directory we are processing.
    let mut target: Option<PathBuf> = None;

    // Tracking the number of workers to use when processing files.
    let mut workers: Option<NonZeroUsize> = None;

    // Argument processing.
    let mut args = args.into_iter().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some(s)
                if s == "--exclude"
                    || s == "-e"
                    || s.starts_with("--exclude=") =>
            {
                let val = if let Some(rest) = s.strip_prefix("--exclude=") {
                    OsString::from(rest)
                } else {
                    let Some(next_val) = args.next() else {
                        eprintln!("Exclude option requires a path.");
                        return ControlFlow::Break(ExitCode::from(2));
                    };
                    next_val
                };

                if val.is_empty() {
                    eprintln!("Exclude option requires a path.");
                    return ControlFlow::Break(ExitCode::from(2));
                }

                if let Some(pattern) = val.to_str().and_then(parse_pattern) {
                    cli_patterns_plus.push_back(pattern);
                } else {
                    eprintln!("Exclude option requires a valid path.");
                    return ControlFlow::Break(ExitCode::from(2));
                }
            }
            Some("--generate-ignore") => {
                gen_ignore = true;
            }
            Some("--help" | "-h") => {
                print_help();
                return ControlFlow::Break(ExitCode::SUCCESS);
            }
            Some(s)
                if s == "--include"
                    || s == "-i"
                    || s.starts_with("--include=") =>
            {
                let val = if let Some(rest) = s.strip_prefix("--include=") {
                    OsString::from(rest)
                } else {
                    let Some(next_val) = args.next() else {
                        eprintln!("Include option requires a path.");
                        return ControlFlow::Break(ExitCode::from(2));
                    };
                    next_val
                };

                if val.is_empty() {
                    eprintln!("Include option requires a path.");
                    return ControlFlow::Break(ExitCode::from(2));
                }

                if let Some(pattern) = val.to_str().and_then(parse_pattern) {
                    cli_patterns_drop.push_back(pattern);
                } else {
                    eprintln!("Include option requires a valid path.");
                    return ControlFlow::Break(ExitCode::from(2));
                }
            }
            Some("--show-configuration") => {
                show_cfg = true;
            }
            Some("--verbose" | "-v") => {
                logger::set_verbose(true);
            }
            Some("--version" | "-V") => {
                println!(
                    "{} {} (spdx {})",
                    ESSPDX_PKG_NAME, ESSPDX_VERSION, SPDX_LICENSE_VERSION,
                );
                return ControlFlow::Break(ExitCode::SUCCESS);
            }
            Some("--workers" | "-w") => {
                let Some(val) = args.next() else {
                    eprintln!(
                        "Option '{}' requires a positive integer.",
                        arg.to_string_lossy()
                    );
                    return ControlFlow::Break(ExitCode::from(2));
                };

                let Ok(n) = parse_positive_usize(val, &arg.to_string_lossy())
                else {
                    return ControlFlow::Break(ExitCode::from(2));
                };
                workers = Some(n);
            }
            Some(s) if s.starts_with("--workers=") => {
                let val = &s["--workers=".len()..];
                let Ok(n) = parse_positive_usize(val, "--workers") else {
                    return ControlFlow::Break(ExitCode::from(2));
                };
                workers = Some(n);
            }
            Some(s) if s.starts_with('-') => {
                eprintln!(
                    "Unknown option: {s}\nTry '--help' for more information."
                );
                return ControlFlow::Break(ExitCode::from(2));
            }
            _ => {
                if target.is_some() {
                    eprintln!(
                        "Unexpected extra argument: {}",
                        arg.to_string_lossy()
                    );
                    return ControlFlow::Break(ExitCode::from(2));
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
            .map(|s| format!("{s}/"))
            .chain(
                DEFAULT_EXCLUDE_DIR_PREFIX_LIST
                    .iter()
                    .map(|s| format!("{s}*/")),
            )
            .chain(
                DEFAULT_EXCLUDE_DIR_SUFFIX_LIST
                    .iter()
                    .map(|s| format!("*{s}/")),
            )
            .collect();

        sorted.sort_unstable();

        sorted.extend(
            DEFAULT_EXCLUDE_NAME_ENTIRE_LIST
                .iter()
                .map(|&s| s.to_owned())
                .chain(
                    DEFAULT_TARGET_EXTENSIONS.iter().map(|s| format!("!.{s}")),
                )
                .chain(DEFAULT_TARGET_NAMES.iter().map(|s| format!("!{s}"))),
        );

        for name in &sorted {
            println!("{name}");
        }

        return ControlFlow::Break(ExitCode::SUCCESS);
    }

    // Determine the target directory to process. If one was not provided, this
    // will utilize the current working directory.
    let target = target.unwrap_or_else(|| PathBuf::from("."));

    if !target.is_dir() {
        eprintln!("target directory does not exist: {}", POSIX(target));
        return ControlFlow::Break(ExitCode::from(2));
    }

    // Load ignore configuration (if any).
    let ignore_cfg = target.join(ESSPDX_IGNORE_FILENAME);
    if ignore_cfg.is_file() {
        verbose!("detected ignore file: {}", POSIX(&ignore_cfg));
        cfg_patterns = compile_patterns(&ignore_cfg);
    }

    // Update pattern entries based on the ignore file configuration.
    opts.update_patterns(cfg_patterns);

    // Update options to add or remove certain exclude configurations
    // overridden on the command line.
    opts.add_excludes(cli_patterns_plus);
    opts.remove_excludes(cli_patterns_drop);

    // Determine the number of working threads to use.
    opts.workers = workers.unwrap_or_else(|| {
        std::thread::available_parallelism().unwrap_or(DEFAULT_WORKERS)
    });

    // If asked to show the configuration, print it now after everything
    // has been setup.
    if show_cfg {
        opts.output();
        return ControlFlow::Break(ExitCode::SUCCESS);
    }

    // Additional verbose prints.
    if logger::is_verbose() {
        verbose!("number of worker threads: {}", opts.workers);

        if let Ok(target_abs) = std::path::absolute(&target) {
            verbose!("directory to process: {}", POSIX(target_abs));
        };
    }

    // Return the prepare options.
    ControlFlow::Continue((EsSpdxCheck { opts }, target))
}

/// Parse a positive integer from an argument.
///
/// This call can be used when argument processing to extract a positive
/// integer value from a string.
///
/// ```
/// let int_value = parse_positive_usize(val, &arg.to_string_lossy());
/// ```
fn parse_positive_usize<S: AsRef<OsStr>>(
    val: S,
    flag: &str,
) -> Result<NonZeroUsize, ExitCode> {
    val.as_ref()
        .to_str()
        .and_then(|s| s.parse::<NonZeroUsize>().ok())
        .ok_or_else(|| {
            eprintln!(
                "Option '{}' requires a positive integer (got '{}').",
                flag,
                val.as_ref().to_string_lossy()
            );
            ExitCode::from(2)
        })
}

/// Prints to the output stream help information about this utility.
fn print_help() {
    println!(
        "{}",
        format!(
            r#"
Usage: {ESSPDX_PKG_NAME} [OPTIONS...] [DIRECTORY]

Arguments:
  [DIRECTORY]           Directory to scan (defaults to working directory)

Options:
  --exclude PATH, --exclude=PATH, -e PATH
                        Exclude paths from the scan
  --generate-ignore     Generating a default ".esspdxignore" configuration
  --help, -h            Print help
  --include PATH, --include=PATH, -i PATH
                        Include paths to be scanned
  --show-configuration  Output the configuration to be used for scanning
  --verbose, -v         Enable verbose prints
  --version, -V         Print version
  --workers N, --workers=N, -w N
                        Configure how many worker threads to use
"#
        )
        .trim()
    );
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn args(items: &[&str]) -> Vec<OsString> {
        items.iter().map(OsString::from).collect()
    }

    #[test]
    fn setup_exclude() {
        let res = setup(args(&["", "--generate-ignore"]));
        assert!(res.is_break());
        let code = res.break_value().unwrap();
        assert_eq!(code, ExitCode::SUCCESS);
    }

    #[test]
    fn setup_exclude_invalid_empty_long_equal() {
        let res = setup(args(&["", "--exclude="]));
        assert!(res.is_break());
        let code = res.break_value().unwrap();
        assert_eq!(code, ExitCode::from(2));
    }

    #[test]
    fn setup_exclude_invalid_empty_long_space() {
        let res = setup(args(&["", "--exclude", ""]));
        assert!(res.is_break());
        let code = res.break_value().unwrap();
        assert_eq!(code, ExitCode::from(2));
    }

    #[test]
    fn setup_exclude_invalid_empty_short() {
        let res = setup(args(&["", "-e", ""]));
        assert!(res.is_break());
        let code = res.break_value().unwrap();
        assert_eq!(code, ExitCode::from(2));
    }

    #[test]
    fn setup_exclude_invalid_missing_long_space() {
        let res = setup(args(&["", "--exclude"]));
        assert!(res.is_break());
        let code = res.break_value().unwrap();
        assert_eq!(code, ExitCode::from(2));
    }

    #[test]
    fn setup_exclude_invalid_missing_short() {
        let res = setup(args(&["", "-e"]));
        assert!(res.is_break());
        let code = res.break_value().unwrap();
        assert_eq!(code, ExitCode::from(2));
    }

    #[test]
    fn setup_exclude_invalid_value_long_equal() {
        let res = setup(args(&["", "--exclude=*"]));
        assert!(res.is_break());
        let code = res.break_value().unwrap();
        assert_eq!(code, ExitCode::from(2));
    }

    #[test]
    fn setup_exclude_invalid_value_long_space() {
        let res = setup(args(&["", "--exclude", "*"]));
        assert!(res.is_break());
        let code = res.break_value().unwrap();
        assert_eq!(code, ExitCode::from(2));
    }

    #[test]
    fn setup_exclude_invalid_value_short() {
        let res = setup(args(&["", "-e", "*"]));
        assert!(res.is_break());
        let code = res.break_value().unwrap();
        assert_eq!(code, ExitCode::from(2));
    }

    #[test]
    fn setup_exclude_valid_long_equal() {
        let res = setup(args(&["", "--exclude=src1/"]));
        assert!(res.is_continue());
        let (ctx, _) = res.continue_value().unwrap();
        assert!(
            ctx.opts.exclude_dirs_entire.contains(OsStr::new("src1")),
            "exclude_dirs_entire was: {:?}",
            ctx.opts.exclude_dirs_entire
        );
    }

    #[test]
    fn setup_exclude_valid_long_space() {
        let res = setup(args(&["", "--exclude", "src2/"]));
        assert!(res.is_continue());
        let (ctx, _) = res.continue_value().unwrap();
        assert!(
            ctx.opts.exclude_dirs_entire.contains(OsStr::new("src2")),
            "exclude_dirs_entire was: {:?}",
            ctx.opts.exclude_dirs_entire
        );
    }

    #[test]
    fn setup_exclude_valid_short() {
        let res = setup(args(&["", "-e", "src3/"]));
        assert!(res.is_continue());
        let (ctx, _) = res.continue_value().unwrap();
        assert!(
            ctx.opts.exclude_dirs_entire.contains(OsStr::new("src3")),
            "exclude_dirs_entire was: {:?}",
            ctx.opts.exclude_dirs_entire
        );
    }

    #[test]
    fn setup_extra_argument_option() {
        let res = setup(args(&["", "-"]));
        assert!(res.is_break());
        let code = res.break_value().unwrap();
        assert_eq!(code, ExitCode::from(2));
    }

    #[test]
    fn setup_extra_argument_positional() {
        let res = setup(args(&["", "mock-dir", "unknown-positional"]));
        assert!(res.is_break());
        let code = res.break_value().unwrap();
        assert_eq!(code, ExitCode::from(2));
    }

    #[test]
    fn setup_generate_ignore() {
        let res = setup(args(&["", "--generate-ignore"]));
        assert!(res.is_break());
        let code = res.break_value().unwrap();
        assert_eq!(code, ExitCode::SUCCESS);
    }

    #[test]
    fn setup_help() {
        let res = setup(args(&["", "--help"]));
        assert!(res.is_break());
        let code = res.break_value().unwrap();
        assert_eq!(code, ExitCode::SUCCESS);
    }

    #[test]
    fn setup_ignores_default() {
        let res = setup(args(&[""]));
        assert!(res.is_continue());
        let (ctx, _) = res.continue_value().unwrap();

        assert!(
            ctx.opts.exclude_dirs_entire.contains(OsStr::new(".git")),
            "exclude_dirs_entire was: {:?}",
            ctx.opts.exclude_dirs_entire
        );

        assert!(
            ctx.opts.target_extensions.contains(OsStr::new("sh")),
            "target_extensions was: {:?}",
            ctx.opts.target_extensions
        );

        assert!(
            ctx.opts.target_names.contains(OsStr::new("makefile")),
            "target_names was: {:?}",
            ctx.opts.target_names
        );
    }

    #[test]
    fn setup_ignores_persisted() {
        let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let assets_dir = manifest_dir.join("tests/assets");
        let mock_dir = assets_dir.join("test-root-ignores");

        let res = setup(args(&["", mock_dir.to_str().unwrap()]));
        assert!(res.is_continue());
        let (ctx, _) = res.continue_value().unwrap();

        assert!(
            ctx.opts
                .exclude_dirs_entire
                .contains(OsStr::new("my-directory")),
            "exclude_dirs_entire was: {:?}",
            ctx.opts.exclude_dirs_entire
        );

        assert!(
            ctx.opts
                .exclude_dirs_prefix
                .contains(OsStr::new(".prefixed-dir")),
            "exclude_dirs_prefix was: {:?}",
            ctx.opts.exclude_dirs_prefix
        );

        assert!(
            ctx.opts
                .exclude_dirs_suffix
                .contains(OsStr::new(".suffixed-dir")),
            "exclude_dirs_suffix was: {:?}",
            ctx.opts.exclude_dirs_suffix
        );

        assert!(
            !ctx.opts.exclude_dirs_entire.contains(OsStr::new(".git")),
            "exclude_dirs_entire was: {:?}",
            ctx.opts.exclude_dirs_entire
        );

        assert!(
            ctx.opts.target_extensions.contains(OsStr::new("xyz")),
            "target_extensions was: {:?}",
            ctx.opts.target_extensions
        );

        assert!(
            !ctx.opts.target_extensions.contains(OsStr::new("sh")),
            "target_extensions was: {:?}",
            ctx.opts.target_extensions
        );

        assert!(
            !ctx.opts
                .exclude_names
                .contains(OsStr::new("somespecialfile")),
            "exclude_names was: {:?}",
            ctx.opts.exclude_names
        );
        assert!(
            ctx.opts
                .target_names
                .contains(OsStr::new("somespecialfile")),
            "target_names was: {:?}",
            ctx.opts.target_names
        );

        assert!(
            ctx.opts.exclude_names.contains(OsStr::new("makefile")),
            "exclude_names was: {:?}",
            ctx.opts.exclude_names
        );
        assert!(
            !ctx.opts.target_names.contains(OsStr::new("makefile")),
            "target_names was: {:?}",
            ctx.opts.target_names
        );
    }

    #[test]
    fn setup_include_invalid_empty_long_equal() {
        let res = setup(args(&["", "--include="]));
        assert!(res.is_break());
        let code = res.break_value().unwrap();
        assert_eq!(code, ExitCode::from(2));
    }

    #[test]
    fn setup_include_invalid_empty_long_space() {
        let res = setup(args(&["", "--include", ""]));
        assert!(res.is_break());
        let code = res.break_value().unwrap();
        assert_eq!(code, ExitCode::from(2));
    }

    #[test]
    fn setup_include_invalid_empty_short() {
        let res = setup(args(&["", "-i", ""]));
        assert!(res.is_break());
        let code = res.break_value().unwrap();
        assert_eq!(code, ExitCode::from(2));
    }

    #[test]
    fn setup_include_invalid_missing_long_space() {
        let res = setup(args(&["", "--include"]));
        assert!(res.is_break());
        let code = res.break_value().unwrap();
        assert_eq!(code, ExitCode::from(2));
    }

    #[test]
    fn setup_include_invalid_missing_short() {
        let res = setup(args(&["", "-i"]));
        assert!(res.is_break());
        let code = res.break_value().unwrap();
        assert_eq!(code, ExitCode::from(2));
    }

    #[test]
    fn setup_include_invalid_value_long_equal() {
        let res = setup(args(&["", "--include=*"]));
        assert!(res.is_break());
        let code = res.break_value().unwrap();
        assert_eq!(code, ExitCode::from(2));
    }

    #[test]
    fn setup_include_invalid_value_long_space() {
        let res = setup(args(&["", "--include", "*"]));
        assert!(res.is_break());
        let code = res.break_value().unwrap();
        assert_eq!(code, ExitCode::from(2));
    }

    #[test]
    fn setup_include_invalid_value_short() {
        let res = setup(args(&["", "-i", "*"]));
        assert!(res.is_break());
        let code = res.break_value().unwrap();
        assert_eq!(code, ExitCode::from(2));
    }

    #[test]
    fn setup_include_valid_long_equal() {
        let res = setup(args(&["", "--include=.git/"]));
        assert!(res.is_continue());
        let (ctx, _) = res.continue_value().unwrap();
        assert!(
            !ctx.opts.exclude_dirs_entire.contains(OsStr::new(".git")),
            "exclude_dirs_entire was: {:?}",
            ctx.opts.exclude_dirs_entire
        );
    }

    #[test]
    fn setup_include_valid_long_space() {
        let res = setup(args(&["", "--include", ".hg/"]));
        assert!(res.is_continue());
        let (ctx, _) = res.continue_value().unwrap();
        assert!(
            !ctx.opts.exclude_dirs_entire.contains(OsStr::new(".hg")),
            "exclude_dirs_entire was: {:?}",
            ctx.opts.exclude_dirs_entire
        );
    }

    #[test]
    fn setup_include_valid_short() {
        let res = setup(args(&["", "-i", ".svn/"]));
        assert!(res.is_continue());
        let (ctx, _) = res.continue_value().unwrap();
        assert!(
            !ctx.opts.exclude_dirs_entire.contains(OsStr::new(".svn")),
            "exclude_dirs_entire was: {:?}",
            ctx.opts.exclude_dirs_entire
        );
    }

    #[test]
    fn setup_root_directory_invalid() {
        let res = setup(args(&["", "this-directory-does-not-exist"]));
        assert!(res.is_break());
        let code = res.break_value().unwrap();
        assert_eq!(code, ExitCode::from(2));
    }

    #[test]
    fn setup_root_directory_valid() {
        let res = setup(args(&["", "src"]));
        assert!(res.is_continue());
        let (_, root) = res.continue_value().unwrap();
        assert_eq!(root, PathBuf::from("src"));
    }

    #[test]
    fn setup_show_configuration() {
        let res = setup(args(&["", "--show-configuration"]));
        assert!(res.is_break());
        let code = res.break_value().unwrap();
        assert_eq!(code, ExitCode::SUCCESS);
    }

    #[test]
    fn setup_version() {
        let res = setup(args(&["", "--version"]));
        assert!(res.is_break());
        let code = res.break_value().unwrap();
        assert_eq!(code, ExitCode::SUCCESS);
    }

    #[test]
    fn setup_workers_invalid_missing_short() {
        let res = setup(args(&["", "-w"]));
        assert!(res.is_break());
        let code = res.break_value().unwrap();
        assert_eq!(code, ExitCode::from(2));
    }

    #[test]
    fn setup_workers_invalid_missing_long_equal() {
        let res = setup(args(&["", "--workers="]));
        assert!(res.is_break());
        let code = res.break_value().unwrap();
        assert_eq!(code, ExitCode::from(2));
    }

    #[test]
    fn setup_workers_invalid_missing_long_space() {
        let res = setup(args(&["", "--workers"]));
        assert!(res.is_break());
        let code = res.break_value().unwrap();
        assert_eq!(code, ExitCode::from(2));
    }

    #[test]
    fn setup_workers_invalid_value_short() {
        let res = setup(args(&["", "-w", "invalid"]));
        assert!(res.is_break());
        let code = res.break_value().unwrap();
        assert_eq!(code, ExitCode::from(2));
    }

    #[test]
    fn setup_workers_invalid_value_long_equal() {
        let res = setup(args(&["", "--workers=invalid"]));
        assert!(res.is_break());
        let code = res.break_value().unwrap();
        assert_eq!(code, ExitCode::from(2));
    }

    #[test]
    fn setup_workers_invalid_value_long_space() {
        let res = setup(args(&["", "--workers", "invalid"]));
        assert!(res.is_break());
        let code = res.break_value().unwrap();
        assert_eq!(code, ExitCode::from(2));
    }

    #[test]
    fn setup_workers_valid_long_equal() {
        let res = setup(args(&["", "--workers=997"]));
        assert!(res.is_continue());
        let (ctx, _) = res.continue_value().unwrap();
        assert_eq!(ctx.opts.workers, NonZeroUsize::new(997).unwrap());
    }

    #[test]
    fn setup_workers_valid_long_space() {
        let res = setup(args(&["", "--workers", "998"]));
        assert!(res.is_continue());
        let (ctx, _) = res.continue_value().unwrap();
        assert_eq!(ctx.opts.workers, NonZeroUsize::new(998).unwrap());
    }

    #[test]
    fn setup_workers_valid_short() {
        let res = setup(args(&["", "-w", "999"]));
        assert!(res.is_continue());
        let (ctx, _) = res.continue_value().unwrap();
        assert_eq!(ctx.opts.workers, NonZeroUsize::new(999).unwrap());
    }

    #[test]
    fn parse_positive_usize_invalid_str() {
        let res = parse_positive_usize(OsStr::new("invalid"), "");
        assert!(res.is_err());
    }

    #[test]
    fn parse_positive_usize_invalid_zero() {
        let res = parse_positive_usize(OsStr::new("0"), "");
        assert!(res.is_err());
    }

    #[test]
    fn parse_positive_usize_valid() {
        assert_eq!(
            parse_positive_usize(OsStr::new("1"), "").ok(),
            NonZeroUsize::new(1)
        );
    }
}
