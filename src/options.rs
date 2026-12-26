// SPDX-License-Identifier: BSD-2-Clause
// Copyright jdknight

use crate::defs::DEFAULT_EXCLUDE_DIR_ENTIRE_LIST;
use crate::defs::DEFAULT_EXCLUDE_DIR_PREFIX_LIST;
use crate::defs::DEFAULT_EXCLUDE_DIR_SUFFIX_LIST;
use crate::defs::DEFAULT_EXCLUDE_EXTENSIONS_ENTIRE_LIST;
use crate::defs::DEFAULT_EXCLUDE_NAME_ENTIRE_LIST;
use crate::defs::DEFAULT_TARGET_EXTENSIONS;
use crate::defs::DEFAULT_TARGET_NAMES;
use crate::defs::DEFAULT_WORKERS;
use crate::util::Pattern;
use crate::util::parse_pattern;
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

    /// Set of extensions to be excluded from checks.
    pub exclude_extensions: HashSet<OsString>,

    /// Set of full name files to be excluded from checks.
    pub exclude_names: HashSet<OsString>,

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

        // Track the extensions we exclude.
        let exclude_extensions: HashSet<OsString> =
            DEFAULT_EXCLUDE_EXTENSIONS_ENTIRE_LIST
                .iter()
                .map(OsString::from)
                .collect();

        // Track the file names we exclude (full name).
        let exclude_names: HashSet<OsString> = DEFAULT_EXCLUDE_NAME_ENTIRE_LIST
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
            exclude_extensions,
            exclude_names,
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
                Pattern::ExtensionExclude(slug) => {
                    self.target_extensions.remove(&slug);
                    self.exclude_extensions.insert(slug);
                }
                Pattern::NameExclude(slug) => {
                    self.target_names.remove(&slug);
                    self.exclude_names.insert(slug);
                }
                // ignore not applicable patterns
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
                Pattern::ExtensionExclude(slug) => {
                    self.exclude_extensions.remove(&slug);
                    self.target_extensions.insert(slug);
                }
                Pattern::NameExclude(slug) => {
                    self.exclude_names.remove(&slug);
                    self.target_names.insert(slug);
                }
                // ignore not applicable patterns
                _ => {}
            }
        }
    }

    /// Update patterns.
    ///
    /// This call accepts a series of configuration patterns to update the
    /// managed hash sets of paths to either add or remove currently configured
    /// excludes.
    pub fn update_patterns(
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
                Pattern::ExtensionInclude(slug) => {
                    self.exclude_extensions.remove(&slug);
                    self.target_extensions.insert(slug);
                }
                Pattern::ExtensionExclude(slug) => {
                    self.target_extensions.remove(&slug);
                    self.exclude_extensions.insert(slug);
                }
                Pattern::NameInclude(slug) => {
                    self.exclude_names.remove(&slug);
                    self.target_names.insert(slug);
                }
                Pattern::NameExclude(slug) => {
                    self.target_names.remove(&slug);
                    self.exclude_names.insert(slug);
                }
            }
        }
    }

    /// Output the current configuration.
    pub fn output(&self) {
        println!("[es-spdx-check configuration]");

        if !self.exclude_dirs_entire.is_empty() {
            let mut sorted: Vec<_> = self.exclude_dirs_entire.iter().collect();
            sorted.sort();

            println!("\n(excluded directories)");
            for entry in sorted {
                println!("{}", entry.to_string_lossy());
            }
        }

        if !self.exclude_dirs_prefix.is_empty() {
            let mut sorted: Vec<_> = self.exclude_dirs_prefix.iter().collect();
            sorted.sort();

            println!("\n(excluded directories; prefixes)");
            for entry in sorted {
                println!("{}", entry.to_string_lossy());
            }
        }

        if !self.exclude_dirs_suffix.is_empty() {
            let mut sorted: Vec<_> = self.exclude_dirs_suffix.iter().collect();
            sorted.sort();

            println!("\n(excluded directories; suffixes)");
            for entry in sorted {
                println!("{}", entry.to_string_lossy());
            }
        }

        if !self.exclude_extensions.is_empty() {
            let mut sorted: Vec<_> = self.exclude_extensions.iter().collect();
            sorted.sort();

            println!("\n(excluded extensions)");
            for entry in sorted {
                println!("{}", entry.to_string_lossy());
            }
        }

        if !self.exclude_names.is_empty() {
            let mut sorted: Vec<_> = self.exclude_names.iter().collect();
            sorted.sort();

            println!("\n(excluded names)");
            for entry in sorted {
                println!("{}", entry.to_string_lossy());
            }
        }

        if !self.target_extensions.is_empty() {
            let mut sorted: Vec<_> = self.target_extensions.iter().collect();
            sorted.sort();

            println!("\n(included extensions)");
            for entry in sorted {
                println!("{}", entry.to_string_lossy());
            }
        }

        if !self.target_names.is_empty() {
            let mut sorted: Vec<_> = self.target_names.iter().collect();
            sorted.sort();

            println!("\n(included names)");
            for entry in sorted {
                println!("{}", entry.to_string_lossy());
            }
        }
    }
}

/// Compiles a list of configuration patterns from a provided file.
///
/// This call reads a file (i.e. ".esspdxignore") and compiles a list of
/// patterns defined in the file. It can then be used to update the internal
/// configuration state.
pub fn compile_patterns(ignore_cfg: &Path) -> VecDeque<Pattern> {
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
            if let Some(pattern) = parse_pattern(line) {
                patterns.push_back(pattern);
            }
        }
    }

    patterns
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

        let target = OsString::from("min.js");
        assert!(
            opts.exclude_extensions.contains(&target),
            "expected {:?} to contain {:?}",
            opts.exclude_extensions,
            target
        );

        let target = OsString::from("config.yml");
        assert!(
            opts.exclude_names.contains(&target),
            "expected {:?} to contain {:?}",
            opts.exclude_names,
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

        opts.update_patterns(vec![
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
        opts.update_patterns(vec![Pattern::DirPrefixExclude(OsString::from(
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

        opts.update_patterns(vec![Pattern::DirSuffixExclude(target.clone())]);

        assert!(
            opts.exclude_dirs_suffix.contains(&target),
            "expected {:?} to contain {:?}",
            opts.exclude_dirs_suffix,
            target
        );
    }

    #[test]
    fn opts_file_extensions_add_excludes_change() {
        let mut opts = EsSpdxOptions::new();

        let target = OsString::from("test.ext");
        assert!(
            !opts.exclude_extensions.contains(&target),
            "not expected {:?} to contain {:?}",
            opts.exclude_extensions,
            target
        );
        assert!(
            !opts.target_extensions.contains(&target),
            "not expected {:?} to contain {:?}",
            opts.target_extensions,
            target
        );

        opts.add_excludes(vec![Pattern::ExtensionExclude(target.clone())]);

        let target = OsString::from("test.ext");
        assert!(
            opts.exclude_extensions.contains(&target),
            "expected {:?} to contain {:?}",
            opts.exclude_extensions,
            target
        );
        assert!(
            !opts.target_extensions.contains(&target),
            "not expected {:?} to contain {:?}",
            opts.target_extensions,
            target
        );
    }

    #[test]
    fn opts_file_extensions_add_excludes_nochange() {
        let mut opts = EsSpdxOptions::new();

        let target = OsString::from("rs");
        assert!(
            !opts.exclude_extensions.contains(&target),
            "not expected {:?} to contain {:?}",
            opts.exclude_extensions,
            target
        );
        assert!(
            opts.target_extensions.contains(&target),
            "expected {:?} to contain {:?}",
            opts.target_extensions,
            target
        );

        opts.add_excludes(vec![Pattern::ExtensionExclude(target.clone())]);

        let target = OsString::from("rs");
        assert!(
            opts.exclude_extensions.contains(&target),
            "expected {:?} to contain {:?}",
            opts.exclude_extensions,
            target
        );
        assert!(
            !opts.target_extensions.contains(&target),
            "not expected {:?} to contain {:?}",
            opts.target_extensions,
            target
        );
    }

    #[test]
    fn opts_file_extensions_existing_change() {
        let mut opts = EsSpdxOptions::new();

        let target = OsString::from("min.js");
        assert!(
            opts.exclude_extensions.contains(&target),
            "expected {:?} to contain {:?}",
            opts.exclude_extensions,
            target
        );
        assert!(
            !opts.target_extensions.contains(&target),
            "not expected {:?} to contain {:?}",
            opts.target_extensions,
            target
        );

        opts.remove_excludes(vec![Pattern::ExtensionExclude(target.clone())]);

        assert!(
            !opts.exclude_extensions.contains(&target),
            "not expected {:?} to contain {:?}",
            opts.exclude_extensions,
            target
        );
        assert!(
            opts.target_extensions.contains(&target),
            "expected {:?} to contain {:?}",
            opts.target_extensions,
            target
        );
    }

    #[test]
    fn opts_file_extensions_existing_nochange() {
        let mut opts = EsSpdxOptions::new();

        let target = OsString::from("min.js");
        assert!(
            opts.exclude_extensions.contains(&target),
            "expected {:?} to contain {:?}",
            opts.exclude_extensions,
            target
        );
        assert!(
            !opts.target_extensions.contains(&target),
            "not expected {:?} to contain {:?}",
            opts.target_extensions,
            target
        );

        opts.add_excludes(vec![Pattern::ExtensionExclude(target.clone())]);

        let target = OsString::from("min.js");
        assert!(
            opts.exclude_extensions.contains(&target),
            "expected {:?} to contain {:?}",
            opts.exclude_extensions,
            target
        );
        assert!(
            !opts.target_extensions.contains(&target),
            "not expected {:?} to contain {:?}",
            opts.target_extensions,
            target
        );
    }

    #[test]
    fn opts_file_extensions_remove_excludes_change() {
        let mut opts = EsSpdxOptions::new();

        let target = OsString::from("rs");
        assert!(
            !opts.exclude_extensions.contains(&target),
            "not expected {:?} to contain {:?}",
            opts.exclude_extensions,
            target
        );
        assert!(
            opts.target_extensions.contains(&target),
            "expected {:?} to contain {:?}",
            opts.target_extensions,
            target
        );

        opts.remove_excludes(vec![Pattern::ExtensionExclude(target.clone())]);

        assert!(
            !opts.exclude_extensions.contains(&target),
            "not expected {:?} to contain {:?}",
            opts.exclude_extensions,
            target
        );
        assert!(
            opts.target_extensions.contains(&target),
            "expected {:?} to contain {:?}",
            opts.target_extensions,
            target
        );
    }

    #[test]
    fn opts_file_extensions_remove_excludes_nochange() {
        let mut opts = EsSpdxOptions::new();

        let target = OsString::from("test.ext");
        assert!(
            !opts.exclude_extensions.contains(&target),
            "not expected {:?} to contain {:?}",
            opts.exclude_extensions,
            target
        );
        assert!(
            !opts.target_extensions.contains(&target),
            "not expected {:?} to contain {:?}",
            opts.target_extensions,
            target
        );

        opts.remove_excludes(vec![Pattern::ExtensionExclude(target.clone())]);

        assert!(
            !opts.exclude_extensions.contains(&target),
            "not expected {:?} to contain {:?}",
            opts.exclude_extensions,
            target
        );
        assert!(
            opts.target_extensions.contains(&target),
            "expected {:?} to contain {:?}",
            opts.target_extensions,
            target
        );
    }

    #[test]
    fn opts_file_extensions_update() {
        let mut opts = EsSpdxOptions::new();

        let target_to_add = OsString::from("test.ext");
        let target_to_rmv = OsString::from("rs");

        assert!(
            !opts.exclude_extensions.contains(&target_to_add),
            "not expected {:?} to contain {:?}",
            opts.exclude_extensions,
            target_to_add
        );
        assert!(
            !opts.target_extensions.contains(&target_to_add),
            "not expected {:?} to contain {:?}",
            opts.target_extensions,
            target_to_add
        );

        assert!(
            !opts.exclude_extensions.contains(&target_to_rmv),
            "not expected {:?} to contain {:?}",
            opts.exclude_extensions,
            target_to_rmv
        );
        assert!(
            opts.target_extensions.contains(&target_to_rmv),
            "expected {:?} to contain {:?}",
            opts.target_extensions,
            target_to_rmv
        );

        opts.update_patterns(vec![
            Pattern::ExtensionInclude(target_to_add.clone()),
            Pattern::ExtensionExclude(target_to_rmv.clone()),
        ]);

        assert!(
            !opts.exclude_extensions.contains(&target_to_add),
            "not expected {:?} to contain {:?}",
            opts.exclude_extensions,
            target_to_add
        );
        assert!(
            opts.target_extensions.contains(&target_to_add),
            "expected {:?} to contain {:?}",
            opts.target_extensions,
            target_to_add
        );

        assert!(
            opts.exclude_extensions.contains(&target_to_rmv),
            "expected {:?} to contain {:?}",
            opts.exclude_extensions,
            target_to_rmv
        );
        assert!(
            !opts.target_extensions.contains(&target_to_rmv),
            "not expected {:?} to contain {:?}",
            opts.target_extensions,
            target_to_rmv
        );
    }

    #[test]
    fn opts_file_names_add_excludes() {
        let mut opts = EsSpdxOptions::new();

        let target = OsString::from("test.ext");
        assert!(
            !opts.exclude_names.contains(&target),
            "not expected {:?} to contain {:?}",
            opts.exclude_names,
            target
        );
        assert!(
            !opts.target_names.contains(&target),
            "not expected {:?} to contain {:?}",
            opts.target_names,
            target
        );

        opts.add_excludes(vec![Pattern::NameExclude(target.clone())]);

        let target = OsString::from("test.ext");
        assert!(
            opts.exclude_names.contains(&target),
            "expected {:?} to contain {:?}",
            opts.exclude_names,
            target
        );
        assert!(
            !opts.target_names.contains(&target),
            "not expected {:?} to contain {:?}",
            opts.target_names,
            target
        );
    }

    #[test]
    fn opts_file_names_remove_excludes() {
        let mut opts = EsSpdxOptions::new();

        let target = OsString::from("credentials.yml");
        assert!(
            opts.exclude_names.contains(&target),
            "expected {:?} to contain {:?}",
            opts.exclude_names,
            target
        );
        assert!(
            !opts.target_names.contains(&target),
            "not expected {:?} to contain {:?}",
            opts.target_names,
            target
        );

        opts.remove_excludes(vec![Pattern::NameExclude(target.clone())]);

        assert!(
            !opts.exclude_names.contains(&target),
            "not expected {:?} to contain {:?}",
            opts.exclude_names,
            target
        );
        assert!(
            opts.target_names.contains(&target),
            "expected {:?} to contain {:?}",
            opts.target_names,
            target
        );
    }

    #[test]
    fn opts_file_names_update() {
        let mut opts = EsSpdxOptions::new();

        let target_to_add = OsString::from("test.ext");
        let target_to_rmv1 = OsString::from("makefile"); // default yes
        let target_to_rmv2 = OsString::from("credentials.yml"); // default no

        assert!(
            !opts.exclude_names.contains(&target_to_add),
            "not expected {:?} to contain {:?}",
            opts.exclude_names,
            target_to_add
        );
        assert!(
            !opts.target_names.contains(&target_to_add),
            "not expected {:?} to contain {:?}",
            opts.target_names,
            target_to_add
        );

        assert!(
            !opts.exclude_names.contains(&target_to_rmv1),
            "not expected {:?} to contain {:?}",
            opts.exclude_names,
            target_to_rmv1
        );
        assert!(
            opts.target_names.contains(&target_to_rmv1),
            "expected {:?} to contain {:?}",
            opts.target_names,
            target_to_rmv1
        );

        assert!(
            opts.exclude_names.contains(&target_to_rmv2),
            "expected {:?} to contain {:?}",
            opts.exclude_names,
            target_to_rmv2
        );
        assert!(
            !opts.target_names.contains(&target_to_rmv2),
            "not expected {:?} to contain {:?}",
            opts.target_names,
            target_to_rmv2
        );

        opts.update_patterns(vec![
            Pattern::NameInclude(target_to_add.clone()),
            Pattern::NameExclude(target_to_rmv1.clone()),
            Pattern::NameExclude(target_to_rmv2.clone()),
        ]);

        assert!(
            !opts.exclude_names.contains(&target_to_add),
            "not expected {:?} to contain {:?}",
            opts.exclude_names,
            target_to_add
        );
        assert!(
            opts.target_names.contains(&target_to_add),
            "expected {:?} to contain {:?}",
            opts.target_names,
            target_to_add
        );

        assert!(
            opts.exclude_names.contains(&target_to_rmv1),
            "expected {:?} to contain {:?}",
            opts.exclude_names,
            target_to_rmv1
        );
        assert!(
            !opts.target_names.contains(&target_to_rmv1),
            "not expected {:?} to contain {:?}",
            opts.target_names,
            target_to_rmv1
        );

        assert!(
            opts.exclude_names.contains(&target_to_rmv2),
            "expected {:?} to contain {:?}",
            opts.exclude_names,
            target_to_rmv2
        );
        assert!(
            !opts.target_names.contains(&target_to_rmv2),
            "not expected {:?} to contain {:?}",
            opts.target_names,
            target_to_rmv2
        );
    }

    #[test]
    fn compile_patterns_check() {
        let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        path.push("tests/assets/sample-configuration.txt");

        let patterns = compile_patterns(path.as_path());
        assert_eq!(
            patterns,
            vec![
                Pattern::DirNameExclude(OsString::from("my-directory")),
                Pattern::DirPrefixExclude(OsString::from(".prefixed-dir")),
                Pattern::DirSuffixExclude(OsString::from(".suffixed-dir")),
                Pattern::DirNameInclude(OsString::from("scan-this-directory")),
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
