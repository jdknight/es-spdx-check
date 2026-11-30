// SPDX-License-Identifier: BSD-2-Clause
// Copyright jdknight

use crate::defs::SPDX_LICENSE_IDENTIFIER;
use crate::logger::verbose;
use crate::spdx::SPDX_EXCEPTIONS_SET;
use crate::spdx::SPDX_LICENSES_SET;
use crate::util::format_path as POSIX;
use std::fs::File;
use std::io::ErrorKind;
use std::io::Read;
use std::path::Path;

/// Number of bytes to read per file to look for a SPDX license identifier mark.
pub const READ_BUF_SIZE: usize = 4096;

/// Process a file and return whether a valid SPDX license identifier exists.
///
/// This call accepts a file path and a buffer to hold file data into. Once
/// a file has been read, it will check the contents to verify a valid SPDX
/// license identifier is configured.
pub fn process_file(path: &Path, buf: &mut [u8; READ_BUF_SIZE]) -> bool {
    verbose!("processing: {}", POSIX(path));

    let Ok(mut file) = File::open(path) else {
        return false;
    };

    let n = loop {
        match file.read(buf) {
            Ok(n) => break n,
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(_) => return false,
        }
    };

    // Ignore files that are empty.
    if n == 0 {
        return true;
    }

    // Check if the file data contains a SPDX license identifier.
    match check_spdx(&buf[..n]) {
        SpdxStatus::Valid => true,
        SpdxStatus::MissingId => {
            eprintln!("missing spdx identifier: {}", POSIX(path));
            false
        }
        SpdxStatus::MissingValue => {
            eprintln!("missing spdx license value: {}", POSIX(path));
            false
        }
        SpdxStatus::InvalidExpression(id) => {
            eprintln!("invalid spdx expression '{}': {}", id, POSIX(path));
            false
        }
    }
}

/// Status for a SPDX license identifier check on a file.
#[derive(Debug, PartialEq, Eq)]
enum SpdxStatus {
    /// Detected a file has a valid SPDX license identifier.
    Valid,
    /// Detected a file has no SPDX license identifier entry.
    MissingId,
    /// Detected a file has a SPDX license identifier with no value.
    MissingValue,
    /// Detected a file has a SPDX license identifier with an invalid value.
    InvalidExpression(String),
}

/// Read the first bytes from a file to validate its SPDX license identifier.
///
/// This call accepts a buffer of data (read from a file) and returns a status
/// representing if the file has a valid SPDX license identifier. Checks for
/// both the identifier key and if the identifier value is a valid entry.
fn check_spdx(data: &[u8]) -> SpdxStatus {
    let text = std::str::from_utf8(data).unwrap_or("").trim_start();

    for line in text.lines() {
        let line = line.trim_start();

        // Check if the meta-key exists in either the first word (plain or
        // multi-line comments) or second word (in a comment).
        let first = line.split_whitespace().next().unwrap_or("");

        let mut rest = if first == SPDX_LICENSE_IDENTIFIER {
            &line[first.len()..]
        } else {
            let after_first = line[first.len()..].trim_start();
            let second = after_first.split_whitespace().next().unwrap_or("");
            if second != SPDX_LICENSE_IDENTIFIER {
                continue;
            }
            &after_first[second.len()..]
        };

        rest = rest.trim();

        // Attempt to detect if the last word in the remaining content is not
        // part of the SPDX expression. If it is not, exclude it from the check.
        #[allow(clippy::collapsible_if)]
        if let Some(last) = rest.split_whitespace().next_back() {
            if !last
                .chars()
                .any(|c| matches!(c, 'a'..='z' | 'A'..='Z' | '0'..='9'))
            {
                rest = rest[..rest.len() - last.len()].trim_end();
            }
        }

        // If no expression, flag that this line is missing a value.
        if rest.is_empty() {
            return SpdxStatus::MissingValue;
        }

        // Check if this is an invalid SPDX expression.
        if !is_valid_spdx(rest) {
            return SpdxStatus::InvalidExpression(rest.to_string());
        }

        // Valid expression.
        return SpdxStatus::Valid;
    }

    SpdxStatus::MissingId
}

/// Check if a SPDX expression is valid.
///
/// This call accepts a prospect SPDX license expression and validates the
/// expression and identifiers/exceptions are sane.
fn is_valid_spdx(input: &str) -> bool {
    let b = input.as_bytes();
    let mut i = 0;
    let mut depth = 0i32;
    let mut expect_id = true;

    // A closure which reads an SPDX token starting at `i`.
    let read_id = |i: &mut usize| {
        let start = *i;
        while b.get(*i).is_some_and(|c| {
            c.is_ascii_alphanumeric() || matches!(c, b'-' | b'.')
        }) {
            *i += 1;
        }
        &input[start..*i]
    };

    // A closure which helps skips whitespace characters in a byte slice.
    let skip_ws = |i: &mut usize| {
        while b.get(*i).is_some_and(u8::is_ascii_whitespace) {
            *i += 1;
        }
    };

    // Process the byte slice, first skipping initial whitespaces before
    // looping through each found token until the end of the slice.
    while {
        skip_ws(&mut i);
        i < b.len()
    } {
        // Check if we are looking for an identifier in the license expression.
        if expect_id {
            // Track opening parentheses for a nested SPDX expression.
            if b[i] == b'(' {
                depth += 1;
                i += 1;
                continue;
            }

            // If expecting an identifier but our next value is empty or is an
            // operator, this is an invalid expression.
            let id = read_id(&mut i);
            if id.is_empty() || matches!(id, "AND" | "OR" | "WITH") {
                return false;
            }

            // Check if this license is a custom license identifier.
            if let Some(custom_license) = id.strip_prefix("LicenseRef-") {
                // At the very least, we need some content for the identifier
                // to be correct.
                if custom_license.is_empty() {
                    return false;
                }
            } else {
                // Check if this identifier is a valid license. If not, we will
                // immediately stop. Note, licenses values are case-insensitive.
                if !exists_in(id, SPDX_LICENSES_SET) {
                    return false;
                }

                // Check if this license has a trailing plus to hint "or-later".
                // If so, we will skip this character.
                if b.get(i) == Some(&b'+') {
                    i += 1;
                }
            }

            // After processing a valid identifier, skip any whitespaces.
            // Note, we will keep track of the position before skipping, since
            // if looking to validate the use of a WITH operator, it is only
            // valid if we have at least one whitespace character.
            let ws_before_with = i;
            skip_ws(&mut i);

            // Check if the next token is a WITH operator. If so, process the
            // identifier and validate it with the accepted exception set.
            if i > ws_before_with
                && input[i..].starts_with("WITH")
                && b.get(i + 4).is_some_and(|c| c.is_ascii_whitespace())
            {
                i += 4;

                // Consume any whitespaces between the operator and the
                // exception.
                skip_ws(&mut i);

                // Stop if the exception is empty.
                let exc = read_id(&mut i);
                if exc.is_empty() {
                    return false;
                }

                // If the exception is empty or not in the known set, flag
                // as an invalid SPDX license expression.

                // Check if this exception is a custom license exception.
                if let Some(custom_exc) = exc.strip_prefix("AdditionRef-") {
                    // At the very least, we need some content for the
                    // exception to be correct.
                    if custom_exc.is_empty() {
                        return false;
                    }
                } else if !exists_in(exc, SPDX_EXCEPTIONS_SET) {
                    return false;
                }
            }

            // Flag that the next token is not expected to be an identifier.
            expect_id = false;
        // Track closing parentheses for the end of a SPDX expression.
        } else if b[i] == b')' {
            depth -= 1;

            // Unmatched parentheses; an invalid expression.
            if depth < 0 {
                return false;
            }

            i += 1;
        } else {
            // It is required to have at least one whitespace before an
            // operator.
            if !b[i - 1].is_ascii_whitespace() {
                return false;
            }

            // If we have another token, it is expected to be an operator.
            match read_id(&mut i) {
                "AND" | "OR" => {
                    // Ensure we have at least one whitespace after this
                    // operator.
                    if !b.get(i).is_some_and(u8::is_ascii_whitespace) {
                        return false;
                    }

                    expect_id = true;
                }
                _ => return false,
            }
        }
    }

    // Verify that we are:
    //  - Not expecting a license identifier (i.e. trailing operator); or,
    //  - We have completed processing all nested SPDX expressions.
    !expect_id && depth == 0
}

/// For a provided set of data (pre-sorted; lowercase), check if the provided
/// entry exists in this set.
fn exists_in(entry: &str, entries: &[&str]) -> bool {
    entries
        .binary_search_by(|&item| {
            item.bytes()
                .cmp(entry.bytes().map(|b| b.to_ascii_lowercase()))
        })
        .is_ok()
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn process_file_missing() {
        let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        path.push("this-file-does-not-exist");

        let mut buf = [0u8; READ_BUF_SIZE];
        assert!(!process_file(path.as_path(), &mut buf));
    }

    #[test]
    fn process_file_spdx_valid_complex() {
        let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        path.push("tests/assets/spdx-check-valid-complex.txt");

        let mut buf = [0u8; READ_BUF_SIZE];
        assert!(process_file(path.as_path(), &mut buf));
    }

    #[test]
    fn process_file_spdx_valid_custom() {
        let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        path.push("tests/assets/spdx-check-valid-custom.txt");

        let mut buf = [0u8; READ_BUF_SIZE];
        assert!(process_file(path.as_path(), &mut buf));
    }

    #[test]
    fn process_file_spdx_valid_exception() {
        let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        path.push("tests/assets/spdx-check-valid-exception.txt");

        let mut buf = [0u8; READ_BUF_SIZE];
        assert!(process_file(path.as_path(), &mut buf));
    }

    #[test]
    fn process_file_spdx_valid_multiple() {
        let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        path.push("tests/assets/spdx-check-valid-multiple.txt");

        let mut buf = [0u8; READ_BUF_SIZE];
        assert!(process_file(path.as_path(), &mut buf));
    }

    #[test]
    fn process_file_spdx_valid_single() {
        let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        path.push("tests/assets/spdx-check-valid-single.txt");

        let mut buf = [0u8; READ_BUF_SIZE];
        assert!(process_file(path.as_path(), &mut buf));
    }

    #[test]
    fn process_file_spdx_invalid_exception() {
        let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        path.push("tests/assets/spdx-check-invalid-exception.txt");

        let mut buf = [0u8; READ_BUF_SIZE];
        assert!(!process_file(path.as_path(), &mut buf));
    }

    #[test]
    fn process_file_spdx_invalid_license() {
        let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        path.push("tests/assets/spdx-check-invalid-license.txt");

        let mut buf = [0u8; READ_BUF_SIZE];
        assert!(!process_file(path.as_path(), &mut buf));
    }

    #[test]
    fn process_file_spdx_missing_key() {
        let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        path.push("tests/assets/spdx-check-missing-key.txt");

        let mut buf = [0u8; READ_BUF_SIZE];
        assert!(!process_file(path.as_path(), &mut buf));
    }

    #[test]
    fn process_file_spdx_missing_value() {
        let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        path.push("tests/assets/spdx-check-missing-value.txt");

        let mut buf = [0u8; READ_BUF_SIZE];
        assert!(!process_file(path.as_path(), &mut buf));
    }

    #[test]
    fn process_file_spdx_comment_checks() {
        let files = [
            "spdx-check-commented-01.txt",
            "spdx-check-commented-02.txt",
            "spdx-check-commented-03.txt",
            "spdx-check-commented-04.txt",
            "spdx-check-commented-05.txt",
            "spdx-check-commented-06.txt",
            "spdx-check-commented-07.txt",
            "spdx-check-commented-08.txt",
            "spdx-check-commented-09.txt",
            "spdx-check-commented-10.txt",
            "spdx-check-commented-11.txt",
            "spdx-check-commented-12.txt",
            "spdx-check-commented-13.txt",
            "spdx-check-commented-14.txt",
            "spdx-check-commented-15.txt",
        ];

        let base_dir =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/assets");
        let mut buf = [0u8; READ_BUF_SIZE];

        for filename in files {
            let path = base_dir.join(filename);
            assert!(process_file(path.as_path(), &mut buf), "{}", filename);
        }
    }

    #[test]
    fn process_file_spdx_shebang() {
        let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        path.push("tests/assets/spdx-check-shebang.txt");

        let mut buf = [0u8; READ_BUF_SIZE];
        assert!(process_file(path.as_path(), &mut buf));
    }

    #[test]
    fn process_file_spdx_empty() {
        let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        path.push("tests/assets/spdx-check-empty.txt");

        let mut buf = [0u8; READ_BUF_SIZE];
        assert!(process_file(path.as_path(), &mut buf));
    }

    #[test]
    fn check_spdx_valid() {
        let input = b"// SPDX-License-Identifier: MIT\nfn main() {}\n";
        assert_eq!(check_spdx(input), SpdxStatus::Valid);
    }

    #[test]
    fn check_spdx_missing_key() {
        let input = b"fn main() {}\n";
        assert_eq!(check_spdx(input), SpdxStatus::MissingId);
    }

    #[test]
    fn check_spdx_missing_value() {
        let input = b"// SPDX-License-Identifier: \nfn main() {}\n";
        assert_eq!(check_spdx(input), SpdxStatus::MissingValue);
    }

    #[test]
    fn check_spdx_invalid_value() {
        let input = b"// SPDX-License-Identifier: INVALID\nfn main() {}\n";
        assert_eq!(
            check_spdx(input),
            SpdxStatus::InvalidExpression("INVALID".to_string())
        );
    }

    #[test]
    fn check_spdx_empty() {
        assert_eq!(check_spdx(b""), SpdxStatus::MissingId);
    }

    #[test]
    fn test_is_valid_spdx() {
        let valid = [
            "BSD-2-Clause",
            "bsd-2-clause",
            "Apache-2.0",
            "GPL-2.0-only OR MIT",
            "GPL-2.0-or-later WITH Classpath-exception-2.0",
            "Apache-2.0+ WITH LLVM-exception",
            "(MIT AND Apache-2.0)",
            "((MIT OR BSD-3-Clause) AND (Apache-2.0 WITH LLVM-exception))",
            "  MIT   AND   Apache-2.0  ",
            "LicenseRef-Custom-1.0",
            "LicenseRef-Custom WITH Classpath-exception-2.0",
            "MIT WITH AdditionRef-Custom-exception",
            "LicenseRef-a WITH AdditionRef-b",
        ];

        let invalid = [
            "",
            " ",
            "()",
            "(BSD-2-Clause",
            "BSD-2-Clause)",
            "((BSD-2-Clause)",
            "(BSD-2-Clause))",
            "BSD-2-Clause AND",
            "AND BSD-2-Clause",
            "BSD-2-Clause OR",
            "OR BSD-2-Clause",
            "BSD-2-Clause WITH",
            "BSD-2-Clause WITH ",
            "BSD-2-Clause WITH (Classpath-exception-2.0)",
            "BSD-2-Clause WITH AND",
            "BSD-2-Clause WITH OR",
            "BSD-2-Clause WITH WITH",
            "BSD-2-Clause WITH AdditionRef-",
            "LicenseRef-",
            "LicenseRef-+ WITH Classpath-exception-2.0",
            "MIT and Apache-2.0",
            "MIT or Apache-2.0",
            "MIT with Classpath-exception-2.0",
            "(MIT)AND(Apache-2.0)",
            "MIT AND(Apache-2.0)",
            "(MIT) AND(Apache-2.0)",
            "MIT(Apache-2.0)",
            "MIT+WITH Classpath-exception-2.0",
            "MIT++",
            "Unknown-License-1.0",
            "MIT WITH Unknown-Exception",
            "MIT ❌ Apache-2.0",
        ];

        for expr in valid {
            assert!(is_valid_spdx(expr), "expected valid: {expr:?}");
        }

        for expr in invalid {
            assert!(!is_valid_spdx(expr), "expected invalid: {expr:?}");
        }
    }
}
