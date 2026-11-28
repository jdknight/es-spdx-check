// SPDX-License-Identifier: BSD-2-Clause
// Copyright jdknight

use std::ffi::OsString;
use std::path::Path;

/// Helper which can find a character that is either a path separator or
/// whitespace character.
const fn is_trim_char(b: &u8) -> bool {
    matches!(*b, b'/' | b'\\') || b.is_ascii_whitespace()
}

/// Normalizes a directory path by trimming leading and trailing slashes
/// and ASCII whitespace.
///
/// Returns `None` if the input is empty or contains only whitespace and
/// path separators.
///
/// # Examples
///
/// ```
/// use std::ffi::OsString;
/// ```
/// ```
/// let dir = OsString::from("folder/");
/// assert_eq!(normalize_dirname(dir), Some(OsString::from("folder")));
/// ```
pub fn normalize_dirname(dir: OsString) -> Option<OsString> {
    // Convert path string into a vector of bytes for manipulation.
    let mut data = dir.into_encoded_bytes();

    // Look for the first position that is not a separator/whitespace. If
    // we have not found a start, this will stop and return `None`.
    let start = data.iter().position(|b| !is_trim_char(b))?;

    // Since we have a start, look for the last position that is not a
    // separator/whitespace. We can unwrap since `start` has already proved
    // that at least one byte exists.
    let end = data.iter().rposition(|b| !is_trim_char(b)).unwrap() + 1;

    // Adjust the window (if needed) to exclude path separators and whitespaces.
    data.copy_within(start..end, 0);
    data.truncate(end - start);

    // Convert the encoded bytes back to an OsString. Since on the mutable
    // bytes only dropped /, \ and ASCI whitespaces; this value should safely
    // convert back to an OsString (i.e. does not break UTF-8/WTF-8).
    Some(unsafe { OsString::from_encoded_bytes_unchecked(data) })
}

/// Types of exclude pattern types.
#[derive(Debug, PartialEq)]
pub enum ExcludePattern {
    /// Provided string is a full directory name.
    Entire(OsString),
    /// Provided string represents a prefix value for a directory to match.
    Prefix(OsString),
    /// Provided string represents a suffix value for a directory to match.
    Suffix(OsString),
    /// Provided string should not be excluded.
    Include(OsString),
}

/// Parse the exclude pattern type from a directory path.
///
/// This call accepts a "raw" directory entry used for an exclude path entry
/// and checks for a basic wildcard prefix/suffix or negation hint. A pattern
/// type is returned with the directory name without the these hints. This
/// allows (un)registering certain entries under respective exclusion lists.
///
/// ```
/// use crate::util::ExcludePattern;
/// use std::ffi::OsString;
/// ```
/// ```
/// let dir = OsString::from("*folder");
/// let expected = ExcludePattern::Suffix(OsString::from("folder"));
/// assert_eq!(parse_exclude_pattern(dir), Some(expected));
/// ```
pub fn parse_exclude_pattern(dir: OsString) -> Option<ExcludePattern> {
    // Convert path string into a vector of bytes for manipulation.
    let mut data = dir.into_encoded_bytes();

    // Check if the first character is an exclamation to hint if this is
    // actually an inclusion hint.
    let has_exclamation = data.first() == Some(&b'!');
    let offset = usize::from(has_exclamation);

    // Look for the first position that is not an asterisk. If we have not
    // found a start, this will stop and return `None`.
    let start = offset + data.iter().position(|&b| b != b'*')?;

    // Since we have a start, look for the last position that is not an
    // asterisk. We can unwrap since `start` has already proved that at
    // least one byte exists.
    let end = data.iter().rposition(|&b| b != b'*').unwrap() + 1;

    // Determine if this was pattern which has a leading asterisk or a
    // trailing asterisk; and decide which pattern type to classify this
    // string under.
    let variant: fn(OsString) -> ExcludePattern = if has_exclamation {
        ExcludePattern::Include
    } else if end < data.len() {
        ExcludePattern::Prefix
    } else if start > 0 {
        ExcludePattern::Suffix
    } else {
        ExcludePattern::Entire
    };

    // Reform the string removing any leading/trailing asterisks.
    if start > 0 {
        data.copy_within(start..end, 0);
    }
    data.truncate(end - start);

    Some(variant(unsafe {
        OsString::from_encoded_bytes_unchecked(data)
    }))
}

/// Types of target entry types.
#[derive(Debug, PartialEq)]
pub enum TargetEntry {
    /// Provided string is an extension check to include.
    ExtensionInclude(OsString),
    /// Provided string is an extension check to exclude.
    ExtensionExclude(OsString),
    /// Provided string is a filename check to include.
    NameInclude(OsString),
    /// Provided string is a filename check to exclude.
    NameExclude(OsString),
}

/// Parse a target entry from a raw target configuration.
///
/// This call accepts a target configuration entry used for hinting file
/// extensions and names to either include or exclude.
pub fn parse_target_entry(entry: &str) -> Option<TargetEntry> {
    let entry = entry.trim().to_lowercase();
    if entry.is_empty() {
        return None;
    }

    // Check if this entry is an "exclude" to hint to unregister an entry.
    if let Some(rest) = entry.strip_prefix('!') {
        let rest = rest.trim();
        if rest.is_empty() {
            return None;
        }

        // If leading with a dot, consider this a file extension check.
        if let Some(ext) = rest.strip_prefix('.') {
            Some(TargetEntry::ExtensionExclude(ext.into()))
        // Otherwise, consider this to be a file name entry.
        } else {
            Some(TargetEntry::NameExclude(rest.into()))
        }
    // If leading with a dot, consider this a file extension check.
    } else if let Some(ext) = entry.strip_prefix('.') {
        Some(TargetEntry::ExtensionInclude(ext.into()))
    // Otherwise, consider this to be a file name entry.
    } else {
        Some(TargetEntry::NameInclude(entry.into()))
    }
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
    fn normalize_dirname_no_change() {
        let input = OsString::from("example");
        assert_eq!(normalize_dirname(input), Some(OsString::from("example")));
    }

    #[test]
    fn normalize_dirname_expected_trims() {
        let input = OsString::from("  /\\test\\ / \n\t");
        assert_eq!(normalize_dirname(input), Some(OsString::from("test")));
    }

    #[test]
    fn normalize_dirname_none_for_empty() {
        assert_eq!(normalize_dirname(OsString::from("")), None);
        assert_eq!(normalize_dirname(OsString::from("   ")), None);
        assert_eq!(normalize_dirname(OsString::from("///\\\\\\")), None);
        assert_eq!(normalize_dirname(OsString::from(" / \\ \n ")), None);
    }

    #[test]
    fn normalize_dirname_unicode_characters() {
        let input = OsString::from(" /📁_folder_日本語/ ");
        assert_eq!(
            normalize_dirname(input),
            Some(OsString::from("📁_folder_日本語"))
        );
    }

    #[cfg(unix)]
    #[test]
    fn normalize_dirname_preserves_invalid_utf8_on_unix() {
        use std::os::unix::ffi::OsStringExt;

        // Verify that a valid Linux path which may not be UTF-8 supported
        // (0xff/0xfe) is maintained.
        let input = OsString::from_vec(b" /dir_\xff_\xfe/ ".to_vec());
        let expected = OsString::from_vec(b"dir_\xff_\xfe".to_vec());
        assert_eq!(normalize_dirname(input), Some(expected));
    }

    #[cfg(windows)]
    #[test]
    fn normalize_dirname_preserves_unpaired_surrogates_on_windows() {
        use std::os::windows::ffi::OsStringExt;

        // Verify that a valid Windows path which may not be UTF-16 supported
        // (unpaired UTF-16 surrogate; 0xd800) is maintained.
        let input: Vec<u16> =
            vec![b' ' as u16, b'\\' as u16, 0xd800, b'/' as u16, b' ' as u16];
        let expected: Vec<u16> = vec![0xd800];

        assert_eq!(
            normalize_dirname(OsString::from_wide(&input)),
            Some(OsString::from_wide(&expected)),
        );
    }

    #[test]
    fn parse_exclude_pattern_no_change() {
        let input = OsString::from("example");
        let output = ExcludePattern::Entire(OsString::from("example"));
        assert_eq!(parse_exclude_pattern(input), Some(output));
    }

    #[test]
    fn parse_exclude_pattern_prefix_hint() {
        let input = OsString::from("example*");
        let output = ExcludePattern::Prefix(OsString::from("example"));
        assert_eq!(parse_exclude_pattern(input), Some(output));
    }

    #[test]
    fn parse_exclude_pattern_suffix_hint() {
        let input = OsString::from("*example");
        let output = ExcludePattern::Suffix(OsString::from("example"));
        assert_eq!(parse_exclude_pattern(input), Some(output));
    }

    #[test]
    fn parse_exclude_pattern_include_hint() {
        let input = OsString::from("!example");
        let output = ExcludePattern::Include(OsString::from("example"));
        assert_eq!(parse_exclude_pattern(input), Some(output));
    }

    #[test]
    fn parse_target_entry_extension_exclude_hint() {
        let input = "!.awesome.extension";
        let output = TargetEntry::ExtensionExclude("awesome.extension".into());
        assert_eq!(parse_target_entry(input), Some(output));
    }

    #[test]
    fn parse_target_entry_extension_include_hint() {
        let input = " .awesome.extension";
        let output = TargetEntry::ExtensionInclude("awesome.extension".into());
        assert_eq!(parse_target_entry(input), Some(output));
    }

    #[test]
    fn parse_target_entry_name_exclude_hint() {
        let input = "!SomeName";
        let output = TargetEntry::NameExclude("somename".into());
        assert_eq!(parse_target_entry(input), Some(output));
    }

    #[test]
    fn parse_target_entry_name_include_hint() {
        let input = "SomeName ";
        let output = TargetEntry::NameInclude("somename".into());
        assert_eq!(parse_target_entry(input), Some(output));
    }

    #[test]
    fn format_path_checks() {
        assert_eq!(format_path("test"), "test");
        assert_eq!(format_path("./test/subfolder"), "test/subfolder");
        assert_eq!(format_path("/opt/test/file"), "/opt/test/file");
        assert_eq!(format_path(r"C:\test\file"), r"C:/test/file");
    }
}
