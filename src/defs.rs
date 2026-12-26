// SPDX-License-Identifier: BSD-2-Clause
// Copyright jdknight

use std::num::NonZeroUsize;

/// Version of this utility.
pub const ESSPDX_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Package name of this utility.
pub const ESSPDX_PKG_NAME: &str = env!("CARGO_PKG_NAME");

/// Default number of workers to use if we cannot detect a good processor count.
pub const DEFAULT_WORKERS: NonZeroUsize = NonZeroUsize::new(4).unwrap();

/// Default file extensions to check for SPDX-License-Identifier.
#[rustfmt::skip]
pub const DEFAULT_TARGET_EXTENSIONS: &[&str] = &[
    "ada",
    "adb",
    "ads",
    "asm",
    "astro",
    "awk",
    "bat",
    "c",
    "cc",
    "cginc",
    "cjs",
    "clj",
    "cljc",
    "cljs",
    "cmake",
    "cmd",
    "coffee",
    "comp",
    "cpp",
    "cr",
    "cs",
    "cts",
    "cxx",
    "d",
    "dart",
    "el",
    "elm",
    "erl",
    "ex",
    "exs",
    "f",
    "f90",
    "f95",
    "fish",
    "for",
    "frag",
    "fs",
    "fsi",
    "fsx",
    "gleam",
    "glsl",
    "go",
    "gql",
    "gradle",
    "graphql",
    "groovy",
    "h",
    "hcl",
    "hh",
    "hlsl",
    "hpp",
    "hrl",
    "hs",
    "hxx",
    "ino",
    "java",
    "jl",
    "js",
    "jsx",
    "kt",
    "kts",
    "less",
    "lhs",
    "lisp",
    "lua",
    "m",
    "metal",
    "mjs",
    "ml",
    "mli",
    "mm",
    "mts",
    "nim",
    "nix",
    "nu",
    "pas",
    "php",
    "phtml",
    "pl",
    "pm",
    "pp",
    "prisma",
    "proto",
    "ps1",
    "psd1",
    "psm1",
    "pug",
    "py",
    "pyi",
    "pyw",
    "r",
    "rb",
    "rkt",
    "rs",
    "rt",
    "s",
    "sass",
    "scala",
    "scm",
    "scss",
    "sh",
    "sol",
    "sql",
    "styl",
    "sv",
    "svelte",
    "svh",
    "swift",
    "tcl",
    "tf",
    "tpl",
    "tpp",
    "ts",
    "tsx",
    "v",
    "vala",
    "vb",
    "vert",
    "vhd",
    "vhdl",
    "vue",
    "wat",
    "wgsl",
    "yaml",
    "yml",
    "zig",
    "zsh",
];

/// Default file names to check for SPDX-License-Identifier.
#[rustfmt::skip]
pub const DEFAULT_TARGET_NAMES: &[&str] = &[
    "build",
    "build.bazel",
    "cmakelists.txt",
    "containerfile",
    "dockerfile",
    "justfile",
    "makefile",
    "procfile",
    "rakefile",
    "vagrantfile",
    "workspace",
];

/// Default list used for directories to exclude/ignore.
#[rustfmt::skip]
pub const DEFAULT_EXCLUDE_DIR_ENTIRE_LIST: &[&str] = &[
    ".angular",
    ".appledouble",
    ".astro",
    ".bzr",
    ".cargo",
    ".cargo-vendor",
    ".cursor",
    ".dart_tool",
    ".git",
    ".gradle",
    ".hg",
    ".idea",
    ".jj",
    ".lore",
    ".mvn",
    ".mypy_cache",
    ".next",
    ".nuxt",
    ".parcel-cache",
    ".pijul",
    ".pytest_cache",
    ".ruff_cache",
    ".svelte-kit",
    ".svn",
    ".terraform",
    ".tox",
    ".turbo",
    ".venv",
    ".vs",
    ".vscode",
    ".xmake",
    "__pycache__",
    "_build",
    "_tmp",
    "cache",
    "coverage",
    "cvs",
    "debug",
    "deps",
    "dist",
    "htmlcov",
    "lc_messages",
    "node_modules",
    "obj",
    "out",
    "output",
    "pods",
    "release",
    "target",
    "temp",
    "tmp",
    "venv",
];

/// Default list used for directory prefixes to exclude/ignore.
#[rustfmt::skip]
pub const DEFAULT_EXCLUDE_DIR_PREFIX_LIST: &[&str] = &[
    ".aider.tags.cache.",
];

/// Default list used for directory suffixes to exclude/ignore.
#[rustfmt::skip]
pub const DEFAULT_EXCLUDE_DIR_SUFFIX_LIST: &[&str] = &[
    ".egg-info",
];

/// Default list used for extensions to exclude/ignore.
#[rustfmt::skip]
pub const DEFAULT_EXCLUDE_EXTENSIONS_ENTIRE_LIST: &[&str] = &[
    "min.js",
];

/// Default list used for file names to exclude/ignore.
#[rustfmt::skip]
pub const DEFAULT_EXCLUDE_NAME_ENTIRE_LIST: &[&str] = &[
    "application.yaml",
    "application.yml",
    "conf.yaml",
    "conf.yml",
    "config.yaml",
    "config.yml",
    "configs.yaml",
    "configs.yml",
    "credentials.yaml",
    "credentials.yml",
    "secrets.yaml",
    "secrets.yml",
    "settings.yaml",
    "settings.yml",
    "values.yaml",
    "values.yml",
];

/// Filename used for an exclude/include file-based configuration.
pub const ESSPDX_IGNORE_FILENAME: &str = ".esspdxignore";

/// Metadata key for a SPDX license identifier.
pub const SPDX_LICENSE_IDENTIFIER: &str = "SPDX-License-Identifier:";

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_target_extensions_have_no_dot() {
        assert!(
            DEFAULT_TARGET_EXTENSIONS
                .iter()
                .all(|p| !p.starts_with('.'))
        );
    }

    #[test]
    fn default_target_patterns_are_lowercase() {
        let lists: [&[&str]; 6] = [
            DEFAULT_TARGET_EXTENSIONS,
            DEFAULT_TARGET_NAMES,
            DEFAULT_EXCLUDE_DIR_PREFIX_LIST,
            DEFAULT_EXCLUDE_DIR_SUFFIX_LIST,
            DEFAULT_EXCLUDE_DIR_ENTIRE_LIST,
            DEFAULT_EXCLUDE_NAME_ENTIRE_LIST,
        ];

        for list in lists {
            for item in list {
                assert!(
                    !item.chars().any(char::is_uppercase),
                    "Expected lowercase, found: {item}"
                );
            }
        }
    }
}
