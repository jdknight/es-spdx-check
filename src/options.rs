// SPDX-License-Identifier: BSD-2-Clause
// Copyright jdknight

use crate::defs::DEFAULT_EXCLUDE_DIR_ENTIRE_LIST;
use crate::defs::DEFAULT_EXCLUDE_DIR_PREFIX_LIST;
use crate::defs::DEFAULT_EXCLUDE_DIR_SUFFIX_LIST;
use crate::defs::DEFAULT_TARGET_EXTENSIONS;
use crate::defs::DEFAULT_TARGET_NAMES;
use crate::defs::DEFAULT_WORKERS;
use crate::util::Pattern;
use crate::util::normalize_dirname;
use crate::util::parse_exclude_pattern;
use crate::util::parse_target_entry;
use std::collections::HashSet;
use std::collections::VecDeque;
use std::ffi::OsString;
use std::num::NonZero;
use std::path::Path;

/// Options of the utility to use at runtime.
pub struct EsSpdxOptions {
    /// Set of full name directories to be excluded from checks.
    pub exclude_dirs_entire: HashSet<OsString>,

    /// Set of prefix values when considering directories to exclude.
    pub exclude_dirs_prefix: HashSet<OsString>,

    /// Set of suffix values when considering directories to exclude.
    pub exclude_dirs_suffix: HashSet<OsString>,

    /// Set of target extensions to consider.
    pub target_extensions: HashSet<OsString>,

    /// Set of target file names to consider.
    pub target_names: HashSet<OsString>,

    /// Number of workers (threads) to use when processing files.
    pub workers: NonZero<usize>,
}

impl EsSpdxOptions {
    /// Create a new options instance.
    ///
    /// Prepares a new options instance populated with defaults for all
    /// tracked configuration options.
    pub fn new() -> Self {
        // Track the directories we exclude (full name).
        let exclude_dirs_entire: HashSet<OsString> =
            DEFAULT_EXCLUDE_DIR_ENTIRE_LIST
                .iter()
                .map(OsString::from)
                .collect();

        // Track the directories we exclude (prefix entries).
        let exclude_dirs_prefix: HashSet<OsString> =
            DEFAULT_EXCLUDE_DIR_PREFIX_LIST
                .iter()
                .map(OsString::from)
                .collect();

        // Track the directories we exclude (suffix entries).
        let exclude_dirs_suffix: HashSet<OsString> =
            DEFAULT_EXCLUDE_DIR_SUFFIX_LIST
                .iter()
                .map(OsString::from)
                .collect();

        // Track target file extensions to consider.
        let target_extensions: HashSet<OsString> = DEFAULT_TARGET_EXTENSIONS
            .iter()
            .copied()
            .map(OsString::from)
            .collect();

        // Track target file names to consider.
        let target_names: HashSet<OsString> = DEFAULT_TARGET_NAMES
            .iter()
            .copied()
            .map(OsString::from)
            .collect();

        Self {
            exclude_dirs_entire,
            exclude_dirs_prefix,
            exclude_dirs_suffix,
            target_extensions,
            target_names,
            workers: DEFAULT_WORKERS,
        }
    }

    /// Register new excludes.
    ///
    /// This call accepts a series of exclude patterns to update the managed
    /// hash sets of paths to add new excludes used in consideration when
    /// walking directories.
    pub fn add_excludes(
        &mut self,
        patterns: impl IntoIterator<Item = Pattern>,
    ) {
        for pattern in patterns {
            match pattern {
                Pattern::DirNameExclude(slug) => {
                    self.exclude_dirs_entire.insert(slug);
                }
                Pattern::DirPrefixExclude(slug) => {
                    self.exclude_dirs_prefix.insert(slug);
                }
                Pattern::DirSuffixExclude(slug) => {
                    self.exclude_dirs_suffix.insert(slug);
                }
                Pattern::DirNameInclude(_slug) => {
                    // ignore; include only for file configuration
                }
                _ => {}
            }
        }
    }

    /// Unregister excludes.
    ///
    /// This call accepts a series of exclude patterns to update the managed
    /// hash sets of paths to remove existing excludes used in consideration
    /// when walking directories.
    pub fn remove_excludes(
        &mut self,
        patterns: impl IntoIterator<Item = Pattern>,
    ) {
        for pattern in patterns {
            match pattern {
                Pattern::DirNameExclude(slug) => {
                    self.exclude_dirs_entire.remove(&slug);
                }
                Pattern::DirPrefixExclude(slug) => {
                    self.exclude_dirs_prefix.remove(&slug);
                }
                Pattern::DirSuffixExclude(slug) => {
                    self.exclude_dirs_suffix.remove(&slug);
                }
                Pattern::DirNameInclude(_slug) => {
                    // ignore; include only for file configuration
                }
                _ => {}
            }
        }
    }

    /// Update excludes.
    ///
    /// This call accepts a series of exclude patterns to update the managed
    /// hash sets of paths to either add or remove currently configured
    /// excludes used in consideration when walking directories.
    pub fn update_excludes(
        &mut self,
        patterns: impl IntoIterator<Item = Pattern>,
    ) {
        for pattern in patterns {
            match pattern {
                Pattern::DirNameExclude(slug) => {
                    self.exclude_dirs_entire.insert(slug);
                }
                Pattern::DirPrefixExclude(slug) => {
                    self.exclude_dirs_prefix.insert(slug);
                }
                Pattern::DirSuffixExclude(slug) => {
                    self.exclude_dirs_suffix.insert(slug);
                }
                Pattern::DirNameInclude(slug) => {
                    self.exclude_dirs_entire.remove(&slug);
                }
                _ => {}
            }
        }
    }

    /// Update targets.
    ///
    /// This call accepts a series of target entries to update the managed
    /// hash sets of file extensions and file names used in consideration when
    /// processed files found when walking directories.
    pub fn update_targets(
        &mut self,
        targets: impl IntoIterator<Item = Pattern>,
    ) {
        for target in targets {
            match target {
                Pattern::ExtensionInclude(slug) => {
                    self.target_extensions.insert(slug);
                }
                Pattern::ExtensionExclude(slug) => {
                    self.target_extensions.remove(&slug);
                }
                Pattern::NameInclude(slug) => {
                    self.target_names.insert(slug);
                }
                Pattern::NameExclude(slug) => {
                    self.target_names.remove(&slug);
                }
                _ => {}
            }
        }
    }
}

/// Compiles a list of ignore patterns from a provided file.
///
/// This call reads a file (i.e. ".esspdxignore") and compiles a list of
/// exclude patterns defined in the file. It can then be used to update the
/// internal exclude configuration state.
pub fn compile_ignore_patterns(ignore_cfg: &Path) -> VecDeque<Pattern> {
    let mut patterns = VecDeque::new();

    if let Ok(content) = std::fs::read_to_string(ignore_cfg) {
        for line in content.lines() {
            // Remove any comments in the file.
            let line = match line.split_once('#') {
                Some((left, _)) => left.trim(),
                None => line.trim(),
            };

            // Ignore empty lines.
            if line.is_empty() {
                continue;
            }

            // For each line, process/parse and either add or remove
            // excludes.
            let os_line = OsString::from(line);
            if let Some(pattern) =
                normalize_dirname(os_line).and_then(parse_exclude_pattern)
            {
                patterns.push_back(pattern);
            }
        }
    }

    patterns
}

/// Compiles a list of file targets to scan from a provided file.
///
/// This call reads a file (i.e. ".esspdxtargets") and compiles a list of
/// file targets defined in the file. This includes file extensions and file
/// names to be processed when updating internal targets to (not) check for.
pub fn compile_file_targets(targets_cfg: &Path) -> VecDeque<Pattern> {
    let mut targets = VecDeque::new();

    if let Ok(content) = std::fs::read_to_string(targets_cfg) {
        for line in content.lines() {
            // Remove any comments in the file.
            let line = match line.split_once('#') {
                Some((left, _)) => left.trim(),
                None => line.trim(),
            };

            // Ignore empty lines.
            if line.is_empty() {
                continue;
            }

            // For each line, attempt to exact a target entry from it.
            if let Some(target) = parse_target_entry(line) {
                targets.push_back(target);
            }
        }
    }

    targets
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn opts_defaults() {
        let opts = EsSpdxOptions::new();

        let target = OsString::from(".git");
        assert!(
            opts.exclude_dirs_entire.contains(&target),
            "expected {:?} to contain {:?}",
            opts.exclude_dirs_entire,
            target
        );

        let target = OsString::from(".aider.tags.cache.");
        assert!(
            opts.exclude_dirs_prefix.contains(&target),
            "expected {:?} to contain {:?}",
            opts.exclude_dirs_prefix,
            target
        );

        let target = OsString::from(".egg-info");
        assert!(
            opts.exclude_dirs_suffix.contains(&target),
            "expected {:?} to contain {:?}",
            opts.exclude_dirs_suffix,
            target
        );

        let target = OsString::from("rs");
        assert!(
            opts.target_extensions.contains(&target),
            "expected {:?} to contain {:?}",
            opts.target_extensions,
            target
        );

        let target = OsString::from("makefile");
        assert!(
            opts.target_names.contains(&target),
            "expected {:?} to contain {:?}",
            opts.target_names,
            target
        );
    }

    #[test]
    fn opts_exclude_dirs_entire_add() {
        let mut opts = EsSpdxOptions::new();

        let target = OsString::from(".new-dir");
        assert!(
            !opts.exclude_dirs_entire.contains(&target),
            "not expected {:?} to contain {:?}",
            opts.exclude_dirs_entire,
            target
        );

        opts.add_excludes(vec![Pattern::DirNameExclude(target.clone())]);

        let target = OsString::from(".new-dir");
        assert!(
            opts.exclude_dirs_entire.contains(&target),
            "expected {:?} to contain {:?}",
            opts.exclude_dirs_entire,
            target
        );
    }

    #[test]
    fn opts_exclude_dirs_entire_remove() {
        let mut opts = EsSpdxOptions::new();

        let target = OsString::from(".git");
        assert!(
            opts.exclude_dirs_entire.contains(&target),
            "expected {:?} to contain {:?}",
            opts.exclude_dirs_entire,
            target
        );

        opts.remove_excludes(vec![Pattern::DirNameExclude(target.clone())]);

        assert!(
            !opts.exclude_dirs_entire.contains(&target),
            "not expected {:?} to contain {:?}",
            opts.exclude_dirs_entire,
            target
        );
    }

    #[test]
    fn opts_exclude_dirs_entire_update() {
        let mut opts = EsSpdxOptions::new();

        let target_to_add = OsString::from(".new-dir");
        let target_to_rmv = OsString::from(".git");

        assert!(
            !opts.exclude_dirs_entire.contains(&target_to_add),
            "not expected {:?} to contain {:?}",
            opts.exclude_dirs_entire,
            target_to_add
        );

        assert!(
            opts.exclude_dirs_entire.contains(&target_to_rmv),
            "expected {:?} to contain {:?}",
            opts.exclude_dirs_entire,
            target_to_rmv
        );

        opts.update_excludes(vec![
            Pattern::DirNameExclude(target_to_add.clone()),
            Pattern::DirNameInclude(target_to_rmv.clone()),
        ]);

        assert!(
            opts.exclude_dirs_entire.contains(&target_to_add),
            "expected {:?} to contain {:?}",
            opts.exclude_dirs_entire,
            target_to_add
        );

        assert!(
            !opts.exclude_dirs_entire.contains(&target_to_rmv),
            "not expected {:?} to contain {:?}",
            opts.exclude_dirs_entire,
            target_to_rmv
        );
    }

    #[test]
    fn opts_exclude_dirs_prefix_add() {
        let mut opts = EsSpdxOptions::new();

        let target = OsString::from(".some-prefix");
        assert!(
            !opts.exclude_dirs_prefix.contains(&target),
            "not expected {:?} to contain {:?}",
            opts.exclude_dirs_prefix,
            target
        );

        opts.add_excludes(vec![Pattern::DirPrefixExclude(target.clone())]);

        assert!(
            opts.exclude_dirs_prefix.contains(&target),
            "expected {:?} to contain {:?}",
            opts.exclude_dirs_prefix,
            target
        );
    }

    #[test]
    fn opts_exclude_dirs_prefix_remove() {
        let mut opts = EsSpdxOptions::new();

        let target = OsString::from(".aider.tags.cache.");
        assert!(
            opts.exclude_dirs_prefix.contains(&target),
            "expected {:?} to contain {:?}",
            opts.exclude_dirs_prefix,
            target
        );

        opts.remove_excludes(vec![Pattern::DirPrefixExclude(target.clone())]);

        let target = OsString::from(".aider.tags.cache.");
        assert!(
            !opts.exclude_dirs_prefix.contains(&target),
            "not expected {:?} to contain {:?}",
            opts.exclude_dirs_prefix,
            target
        );
    }

    #[test]
    fn opts_exclude_dirs_prefix_update() {
        let mut opts = EsSpdxOptions::new();
        opts.update_excludes(vec![Pattern::DirPrefixExclude(OsString::from(
            ".some-prefix",
        ))]);

        let target = OsString::from(".some-prefix");
        assert!(
            opts.exclude_dirs_prefix.contains(&target),
            "expected {:?} to contain {:?}",
            opts.exclude_dirs_prefix,
            target
        );
    }

    #[test]
    fn opts_exclude_dirs_suffix_add() {
        let mut opts = EsSpdxOptions::new();

        let target = OsString::from(".some-suffix");
        assert!(
            !opts.exclude_dirs_suffix.contains(&target),
            "not expected {:?} to contain {:?}",
            opts.exclude_dirs_suffix,
            target
        );

        opts.add_excludes(vec![Pattern::DirSuffixExclude(target.clone())]);

        assert!(
            opts.exclude_dirs_suffix.contains(&target),
            "expected {:?} to contain {:?}",
            opts.exclude_dirs_suffix,
            target
        );
    }

    #[test]
    fn opts_exclude_dirs_suffix_remove() {
        let mut opts = EsSpdxOptions::new();

        let target = OsString::from(".egg-info");
        assert!(
            opts.exclude_dirs_suffix.contains(&target),
            "expected {:?} to contain {:?}",
            opts.exclude_dirs_suffix,
            target
        );

        opts.remove_excludes(vec![Pattern::DirSuffixExclude(target.clone())]);

        assert!(
            !opts.exclude_dirs_suffix.contains(&target),
            "not expected {:?} to contain {:?}",
            opts.exclude_dirs_suffix,
            target
        );
    }

    #[test]
    fn opts_exclude_dirs_suffix_update() {
        let mut opts = EsSpdxOptions::new();

        let target = OsString::from(".some-suffix");
        assert!(
            !opts.exclude_dirs_suffix.contains(&target),
            "not expected {:?} to contain {:?}",
            opts.exclude_dirs_suffix,
            target
        );

        opts.update_excludes(vec![Pattern::DirSuffixExclude(target.clone())]);

        assert!(
            opts.exclude_dirs_suffix.contains(&target),
            "expected {:?} to contain {:?}",
            opts.exclude_dirs_suffix,
            target
        );
    }

    #[test]
    fn opts_update_targets() {
        let mut opts = EsSpdxOptions::new();

        let ext_to_add = OsString::from("some-custom-extension");
        let ext_to_rmv = OsString::from("rs");
        let name_to_add = OsString::from("some-custom-filename");
        let name_to_rmv = OsString::from("makefile");

        assert!(
            opts.target_extensions.contains(&ext_to_rmv),
            "expected {:?} to contain {:?}",
            opts.target_extensions,
            ext_to_rmv
        );

        assert!(
            !opts.target_extensions.contains(&ext_to_add),
            "not expected {:?} to contain {:?}",
            opts.target_extensions,
            ext_to_add
        );

        assert!(
            opts.target_names.contains(&name_to_rmv),
            "expected {:?} to contain {:?}",
            opts.target_names,
            name_to_rmv
        );

        assert!(
            !opts.target_names.contains(&name_to_add),
            "not expected {:?} to contain {:?}",
            opts.target_names,
            name_to_add
        );

        opts.update_targets(vec![
            Pattern::ExtensionInclude(ext_to_add.clone()),
            Pattern::ExtensionExclude(ext_to_rmv.clone()),
            Pattern::NameInclude(name_to_add.clone()),
            Pattern::NameExclude(name_to_rmv.clone()),
        ]);

        assert!(
            !opts.target_extensions.contains(&ext_to_rmv),
            "not expected {:?} to contain {:?}",
            opts.target_extensions,
            ext_to_rmv
        );

        assert!(
            opts.target_extensions.contains(&ext_to_add),
            "expected {:?} to contain {:?}",
            opts.target_extensions,
            ext_to_add
        );

        assert!(
            !opts.target_names.contains(&name_to_rmv),
            "not expected {:?} to contain {:?}",
            opts.target_names,
            name_to_rmv
        );

        assert!(
            opts.target_names.contains(&name_to_add),
            "expected {:?} to contain {:?}",
            opts.target_names,
            name_to_add
        );
    }

    #[test]
    fn compile_ignore_patterns_check() {
        let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        path.push("tests/assets/sample-ignore-patterns.txt");

        let patterns = compile_ignore_patterns(path.as_path());
        assert_eq!(
            patterns,
            vec![
                Pattern::DirNameExclude(OsString::from("my-directory")),
                Pattern::DirNameExclude(OsString::from("another-directory")),
                Pattern::DirPrefixExclude(OsString::from(".prefixed-dir")),
                Pattern::DirSuffixExclude(OsString::from(".suffixed-dir")),
                Pattern::DirNameInclude(OsString::from("scan-this-directory")),
            ]
        );
    }

    #[test]
    fn compile_file_targets_check() {
        let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        path.push("tests/assets/sample-file-targets.txt");

        let targets = compile_file_targets(path.as_path());
        assert_eq!(
            targets,
            vec![
                Pattern::ExtensionInclude(OsString::from("awesome.extension")),
                Pattern::ExtensionInclude(OsString::from("xyz")),
                Pattern::ExtensionExclude(OsString::from("another-extension")),
                Pattern::NameInclude(OsString::from("somespecialfile")),
                Pattern::NameInclude(OsString::from("anotherfile.cfg")),
                Pattern::NameExclude(OsString::from("excludethisfile.ext")),
                Pattern::NameExclude(OsString::from("excludeanotherfile")),
            ]
        );
    }
}
