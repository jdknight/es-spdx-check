# MAINTAINERS

## Quirk checks

To quickly format the source:

```
cargo fmt
```

To quickly lint the source:

```
cargo clippy
```

To perform a single unit test run:

```
cargo test
```

To perform coverage checks:

```
cargo llvm-cov --no-cfg-coverage --html
```

## Full checks

Before any release, run various checks:

```
./support/task-full-check.sh
```

## Release commands

Update the `version` value (dropping `-dev0`) in `Cargo.toml` and perform an
update:

```
cargo update
```

Set the release date and version in `Documentation/es-spdx-check.1`.

Set the release date in `CHANGELOG.md`.

Prepare a local commit with the summary `es-spdx-check <version>`.

Prepare a release tag on the commit:

```shell-session
git tag -s -a v<version> <hash> -m "es-spdx-check <version>"
git verify-tag <tag>
```

Push up the release tag:

```shell-session
git push origin <tag>
```

Once published, update the draft release on GitHub to a non-draft state.

Update the `version` value (bumping and adding `-dev0`) in `Cargo.toml` and
perform an update:

```
cargo update
```

Commit the change with the summary `es-spdx-check <next-version>-dev0`.

## Updating SPDX license information

Update the SPDX license version in this configuration file:

```
./support/spdx-license-data.ini
```

Then update the internal SPDX license database by running:

```
./support/update-spdx-license-data.py
```
