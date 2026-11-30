// SPDX-License-Identifier: BSD-2-Clause
// Copyright jdknight

use std::ffi::OsStr;
use std::ffi::OsString;
use std::path::Path;

/// Types of configuration pattern types.
#[derive(Debug, PartialEq)]
pub enum Pattern {
    /// Provided string is a full directory name to exclude.
    DirNameExclude(OsString),
    /// Provided string is a full directory name to include.
    DirNameInclude(OsString),
    /// Provided string represents a prefix value for a directory to exclude.
    DirPrefixExclude(OsString),
    /// Provided string represents a suffix value for a directory to exclude.
    DirSuffixExclude(OsString),
    /// Provided string is an extension check to exclude.
    ExtensionExclude(OsString),
    /// Provided string is an extension check to include.
    ExtensionInclude(OsString),
    /// Provided string is a filename check to exclude.
    NameExclude(OsString),
    /// Provided string is a filename check to include.
    NameInclude(OsString),
}

/// Parse a configuration pattern type from a raw configuration string.
///
/// This call accepts a raw pattern entry used for an exclude/include path entry
/// and checks for a basic wildcard prefix/suffix or negation hint. A pattern
/// type is returned with the path name without the these hints. This allows
/// (un)registering certain entries under respective exclusion/inclusion lists.
///
/// ```
/// use crate::util::Pattern;
/// use std::ffi::OsString;
/// ```
/// ```
/// let dir = OsString::from("*folder/");
/// let expected = Pattern::DirSuffixExclude(OsString::from("folder"));
/// assert_eq!(parse_pattern(dir), Some(expected));
/// ```
pub fn parse_pattern<S: AsRef<OsStr>>(entry: S) -> Option<Pattern> {
    let data = entry.as_ref().as_encoded_bytes();

    // Check if the first character is an exclamation to hint if this is
    // actually an negation hint.
    let is_negation = data.first() == Some(&b'!');
    let mut offset = usize::from(is_negation);

    // Check if the last character is a path separator to hint if this is
    // directory-related pattern configuration.
    let is_directory = matches!(data.last(), Some(b'/' | b'\\'));
    let tail_offset = usize::from(is_directory);

    // Check if a file-related entry, if this is a extension hint.
    let is_extension = !is_directory && data.get(offset) == Some(&b'.');
    offset += usize::from(is_extension);

    // Narrow down the value to exclude any pattern type hints.
    let inner = &data[offset..data.len().saturating_sub(tail_offset)];

    // Look for the first position that is not an asterisk. If we have not
    // found a start, this will stop and return `None`.
    let start = inner.iter().position(|&b| b != b'*')?;

    // Since we have a start, look for the last position that is not an
    // asterisk. We can unwrap since `start` has already proved that at
    // least one byte exists.
    let end = inner.iter().rposition(|&b| b != b'*').unwrap() + 1;

    // Track if this was a prefix hint.
    //
    // A entry may have set a prefix and suffix hint, but we only support
    // one of these. We default to a prefix hint over a suffix hint.
    let is_prefix_hint = end < inner.len();

    // Reform the string removing any leading/trailing asterisks and lower case
    // since our case-insensitive.
    let trimmed = &inner[start..end].to_ascii_lowercase();

    // Decide which pattern type to classify this string under.
    let variant: fn(OsString) -> Pattern = if is_directory {
        if is_negation {
            Pattern::DirNameInclude
        } else if is_prefix_hint {
            Pattern::DirPrefixExclude
        } else if start > 0 {
            Pattern::DirSuffixExclude
        } else {
            Pattern::DirNameExclude
        }
    } else if is_extension && is_negation {
        Pattern::ExtensionInclude
    } else if is_extension {
        Pattern::ExtensionExclude
    } else if is_negation {
        Pattern::NameInclude
    } else {
        Pattern::NameExclude
    };

    Some(variant(
        unsafe { OsStr::from_encoded_bytes_unchecked(trimmed) }.to_os_string(),
    ))
}

/// Format a path into a consistent output for user display.
///
/// Helps format the output of a path to be consistent no matter what platform
/// this utility is being run on.
pub fn format_path(path: impl AsRef<Path>) -> String {
    let s = path.as_ref().to_string_lossy();
    let stripped = s
        .strip_prefix("./")
        .or_else(|| s.strip_prefix(r".\"))
        .unwrap_or(&s);

    stripped.replace('\\', "/")
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_pattern_dir_exclude_default() {
        let input = "example/";
        let output = Pattern::DirNameExclude(OsString::from("example"));
        assert_eq!(parse_pattern(input), Some(output));
    }

    #[test]
    fn parse_pattern_dir_exclude_prefix_hint() {
        let input = "example*/";
        let output = Pattern::DirPrefixExclude(OsString::from("example"));
        assert_eq!(parse_pattern(input), Some(output));
    }

    #[test]
    fn parse_pattern_dir_exclude_suffix_hint() {
        let input = "*example/";
        let output = Pattern::DirSuffixExclude(OsString::from("example"));
        assert_eq!(parse_pattern(input), Some(output));
    }

    #[test]
    fn parse_pattern_dir_include_hint() {
        let input = "!example/";
        let output = Pattern::DirNameInclude(OsString::from("example"));
        assert_eq!(parse_pattern(input), Some(output));
    }

    #[test]
    fn parse_pattern_empty_direct() {
        let input = "";
        assert_eq!(parse_pattern(input), None);
    }

    #[test]
    fn parse_pattern_empty_directory_posix() {
        let input = "/";
        assert_eq!(parse_pattern(input), None);
    }

    #[test]
    fn parse_pattern_empty_directory_windows() {
        let input = "\\";
        assert_eq!(parse_pattern(input), None);
    }

    #[test]
    fn parse_pattern_empty_exclude_hint() {
        let input = "!";
        assert_eq!(parse_pattern(input), None);
    }

    #[test]
    fn parse_pattern_empty_extension_hint() {
        let input = ".";
        assert_eq!(parse_pattern(input), None);
    }

    #[test]
    fn parse_pattern_empty_mixed() {
        let input = "!/";
        assert_eq!(parse_pattern(input), None);
    }

    #[test]
    fn parse_pattern_empty_wildcard_hint() {
        let input = "***";
        assert_eq!(parse_pattern(input), None);
    }

    #[test]
    fn parse_pattern_file_extension_include_hint() {
        let input = "!.awesome.ext";
        let output = Pattern::ExtensionInclude(OsString::from("awesome.ext"));
        assert_eq!(parse_pattern(input), Some(output));
    }

    #[test]
    fn parse_pattern_file_extension_exclude_hint() {
        let input = ".awesome.ext";
        let output = Pattern::ExtensionExclude(OsString::from("awesome.ext"));
        assert_eq!(parse_pattern(input), Some(output));
    }

    #[test]
    fn parse_pattern_file_name_exclude_hint() {
        let input = "SomeName";
        let output = Pattern::NameExclude(OsString::from("somename"));
        assert_eq!(parse_pattern(input), Some(output));
    }

    #[test]
    fn parse_pattern_file_name_include_hint() {
        let input = "!SomeName";
        let output = Pattern::NameInclude(OsString::from("somename"));
        assert_eq!(parse_pattern(input), Some(output));
    }

    #[test]
    fn format_path_checks() {
        assert_eq!(format_path("test"), "test");
        assert_eq!(format_path("./test/subfolder"), "test/subfolder");
        assert_eq!(format_path("/opt/test/file"), "/opt/test/file");
        assert_eq!(format_path(r"C:\test\file"), r"C:/test/file");
    }
}
