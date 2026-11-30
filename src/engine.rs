// SPDX-License-Identifier: BSD-2-Clause
// Copyright jdknight

use crate::options::EsSpdxOptions;
use crate::process::READ_BUF_SIZE;
use crate::process::process_file;
use std::borrow::Cow;
use std::ffi::OsStr;
use std::path::Path;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;
use std::sync::mpsc;

/// Queue capacity for internal MPSC used to process files in threads.
const QUEUE_CAPACITY: usize = 512;

pub struct EsSpdxCheck {
    /// Runtime options for this utility run.
    pub opts: EsSpdxOptions,
}

impl EsSpdxCheck {
    /// Run the main engine of this utility.
    ///
    /// This call accepts a root path to be scanned for files with SPDX license
    /// identifiers. The provided directory will be walked for files based on
    /// the configured exclusion and target entries. For any found file to be
    /// processed, it will offload processing to a worker thread.
    pub fn run(&self, root: PathBuf) -> bool {
        // Prepare channels to allow communication with main/walking thread
        // and file processing threads.
        let (tx, rx) = mpsc::sync_channel::<PathBuf>(QUEUE_CAPACITY);

        // Use a mutex to manage threads pulling in queued files to process.
        let rx = std::sync::Mutex::new(rx);

        // Tracking if an issue has been detected (e.g. missing SPDX license
        // identifiers).
        let has_issue = AtomicBool::new(false);

        // Spawn worker threads.
        std::thread::scope(|s| {
            for _ in 0..self.opts.workers.get() {
                let has_issue = &has_issue;
                let rx = &rx;

                s.spawn(move || {
                    // Prepare a thread buffer to read file data into.
                    let mut buf = [0u8; READ_BUF_SIZE];

                    loop {
                        // Wait for a path to be provided to use.
                        let path = {
                            let guard = rx.lock().unwrap();
                            guard.recv()
                        };

                        match path {
                            // If we have received a file, process it.
                            Ok(path) => {
                                if !process_file(&path, &mut buf) {
                                    has_issue.store(true, Ordering::Relaxed);
                                }
                            }
                            // No path; shutting down.
                            Err(_) => break,
                        }
                    }
                });
            }

            // Walk the root directory for any files to process.
            let mut path_buf = root;
            self.walk_files(&mut path_buf, &tx);

            // Signal we are done processing.
            drop(tx);
        });

        // Return if we have been successful.
        !has_issue.into_inner()
    }

    /// Walk for files in the provided directory path to be processed.
    ///
    /// This call accepts a provided directory and will walk through processing
    /// applicable files. Will dive into other directories found.
    fn walk_files(&self, dir: &mut PathBuf, tx: &mpsc::SyncSender<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(&*dir) else {
            return;
        };

        for entry in entries {
            let Ok(entry) = entry else {
                continue;
            };

            let Ok(file_type) = entry.file_type() else {
                continue;
            };

            let file_name = entry_file_name(&entry);

            // If this is a file, check if we should process it.
            if file_type.is_file() {
                if self.matches_file(Path::new(&file_name)) {
                    // File matches an extension/name we aim to process. Push
                    // this file to a process thread to scan.
                    dir.push(file_name);
                    let send_res = tx.send(dir.clone());
                    dir.pop();

                    if send_res.is_err() {
                        break;
                    }
                }
            // If this is a directory, check if we will walk it for files.
            } else if file_type.is_dir() && self.matches_directory(&file_name) {
                // A valid directory to process; walk it.
                dir.push(file_name);
                self.walk_files(dir, tx);
                dir.pop();
            }
        }
    }

    /// Check if a directory entry matches a path to consider for processing.
    ///
    /// This call accepts a directory path and checks if the utility is
    /// configured to process this directory. It will check against exclusion
    /// sets and return a boolean on if it should be processed.
    fn matches_directory(&self, path: &OsStr) -> bool {
        // Ignore directory if this is a perfect match on our directory
        // exclude list.
        if self
            .opts
            .exclude_dirs_entire
            .iter()
            .any(|d| d.eq_ignore_ascii_case(path))
        {
            return false;
        }

        let name = path.as_encoded_bytes();

        // Ignore directory if this directory starts with a prefix
        // configuration we ignore.
        if self
            .opts
            .exclude_dirs_prefix
            .iter()
            .map(|p| p.as_encoded_bytes())
            .any(|p| {
                name.split_at_checked(p.len())
                    .is_some_and(|(head, _)| head.eq_ignore_ascii_case(p))
            })
        {
            return false;
        }

        // Ignore directory if this directory ends with a suffix
        // configuration we ignore.
        if self
            .opts
            .exclude_dirs_suffix
            .iter()
            .map(|p| p.as_encoded_bytes())
            .any(|p| {
                name.len()
                    .checked_sub(p.len())
                    .and_then(|start| name.split_at_checked(start))
                    .is_some_and(|(_, tail)| tail.eq_ignore_ascii_case(p))
            })
        {
            return false;
        }

        true
    }

    /// Check if a file entry matches a target path to consider for processing.
    ///
    /// This call accepts a file path and checks if the utility is configured
    /// to process such a file. It will compare the detected file extension
    /// or even the file name (based on configured targets) and return a
    /// boolean on if it should be processed.
    fn matches_file(&self, path: &Path) -> bool {
        // Check if this file name matches a file to exclude.
        #[allow(clippy::collapsible_if)]
        if let Some(name) = path.file_name() {
            if self
                .opts
                .exclude_names
                .iter()
                .any(|t| t.eq_ignore_ascii_case(name))
            {
                return false;
            }
        }

        // Check if we have a match for this entry for any registered
        // extension.
        #[allow(clippy::collapsible_if)]
        if let Some(ext) = path.extension() {
            if self
                .opts
                .target_extensions
                .iter()
                .any(|t| t.eq_ignore_ascii_case(ext))
            {
                return true;
            }
        }

        // Check if we have a match for the full file name.
        #[allow(clippy::collapsible_if)]
        if let Some(name) = path.file_name() {
            if self
                .opts
                .target_names
                .iter()
                .any(|t| t.eq_ignore_ascii_case(name))
            {
                return true;
            }
        }

        false
    }
}

/// Returns the entry's file name, borrowing zero-copy on Unix when supported
/// and falling back to an owned `OsString` otherwise.
#[inline]
fn entry_file_name(entry: &std::fs::DirEntry) -> Cow<'_, std::ffi::OsStr> {
    #[cfg(all(unix, feature = "file-name-ref"))]
    {
        use std::os::unix::fs::DirEntryExt;
        return Cow::Borrowed(entry.file_name_ref());
    }

    #[allow(unreachable_code)]
    Cow::Owned(entry.file_name())
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_example_invalid_01_default_fail() {
        let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let assets_dir = manifest_dir.join("tests/assets");
        let example_dir = assets_dir.join("test-root-example-invalid-01");

        let opts = EsSpdxOptions::new();
        let ctx = EsSpdxCheck { opts };

        let success = ctx.run(example_dir);
        assert!(!success);
    }

    #[test]
    fn run_example_invalid_01_exclude_pass() {
        let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let assets_dir = manifest_dir.join("tests/assets");
        let example_dir = assets_dir.join("test-root-example-invalid-01");

        let mut opts = EsSpdxOptions::new();
        opts.exclude_names.insert("test.c".into());
        let ctx = EsSpdxCheck { opts };

        let success = ctx.run(example_dir);
        assert!(success);
    }

    #[test]
    fn run_example_invalid_02_default_fail() {
        let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let assets_dir = manifest_dir.join("tests/assets");
        let example_dir = assets_dir.join("test-root-example-invalid-02");

        let opts = EsSpdxOptions::new();
        let ctx = EsSpdxCheck { opts };

        let success = ctx.run(example_dir);
        assert!(!success);
    }

    #[test]
    fn run_example_invalid_02_exclude_entire_pass() {
        let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let assets_dir = manifest_dir.join("tests/assets");
        let example_dir = assets_dir.join("test-root-example-invalid-02");

        let mut opts = EsSpdxOptions::new();
        opts.exclude_dirs_entire
            .insert("prefix-subdir-suffix".into());
        let ctx = EsSpdxCheck { opts };

        let success = ctx.run(example_dir);
        assert!(success);
    }

    #[test]
    fn run_example_invalid_02_prefix_entire_pass() {
        let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let assets_dir = manifest_dir.join("tests/assets");
        let example_dir = assets_dir.join("test-root-example-invalid-02");

        let mut opts = EsSpdxOptions::new();
        opts.exclude_dirs_prefix.insert("prefix-".into());
        let ctx = EsSpdxCheck { opts };

        let success = ctx.run(example_dir);
        assert!(success);
    }

    #[test]
    fn run_example_invalid_02_suffix_entire_pass() {
        let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let assets_dir = manifest_dir.join("tests/assets");
        let example_dir = assets_dir.join("test-root-example-invalid-02");

        let mut opts = EsSpdxOptions::new();
        opts.exclude_dirs_suffix.insert("-suffix".into());
        let ctx = EsSpdxCheck { opts };

        let success = ctx.run(example_dir);
        assert!(success);
    }

    #[test]
    fn run_example_valid_01_default_pass() {
        let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let assets_dir = manifest_dir.join("tests/assets");
        let example_dir = assets_dir.join("test-root-example-valid-01");

        let opts = EsSpdxOptions::new();
        let ctx = EsSpdxCheck { opts };

        let success = ctx.run(example_dir);
        assert!(success);
    }

    #[test]
    fn run_example_valid_01_exclude_entire_fail() {
        let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let assets_dir = manifest_dir.join("tests/assets");
        let example_dir = assets_dir.join("test-root-example-valid-01");

        let mut opts = EsSpdxOptions::new();
        opts.exclude_dirs_entire.remove(OsStr::new("obj"));
        let ctx = EsSpdxCheck { opts };

        let success = ctx.run(example_dir);
        assert!(!success);
    }

    #[test]
    fn run_example_valid_02_default_pass() {
        let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let assets_dir = manifest_dir.join("tests/assets");
        let example_dir = assets_dir.join("test-root-example-valid-02");

        let opts = EsSpdxOptions::new();
        let ctx = EsSpdxCheck { opts };

        let success = ctx.run(example_dir);
        assert!(success);
    }

    #[test]
    fn run_example_valid_02_exclude_prefix_fail() {
        let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let assets_dir = manifest_dir.join("tests/assets");
        let example_dir = assets_dir.join("test-root-example-valid-02");

        let mut opts = EsSpdxOptions::new();
        opts.exclude_dirs_prefix
            .remove(OsStr::new(".aider.tags.cache."));
        let ctx = EsSpdxCheck { opts };

        let success = ctx.run(example_dir);
        assert!(!success);
    }

    #[test]
    fn run_example_valid_03_default_pass() {
        let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let assets_dir = manifest_dir.join("tests/assets");
        let example_dir = assets_dir.join("test-root-example-valid-03");

        let opts = EsSpdxOptions::new();
        let ctx = EsSpdxCheck { opts };

        let success = ctx.run(example_dir);
        assert!(success);
    }

    #[test]
    fn run_example_valid_03_exclude_suffix_fail() {
        let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let assets_dir = manifest_dir.join("tests/assets");
        let example_dir = assets_dir.join("test-root-example-valid-03");

        let mut opts = EsSpdxOptions::new();
        opts.exclude_dirs_suffix.remove(OsStr::new(".egg-info"));
        let ctx = EsSpdxCheck { opts };

        let success = ctx.run(example_dir);
        assert!(!success);
    }
}
