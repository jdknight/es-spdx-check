# es-spdx-check

[![pip Version](https://badgen.net/pypi/v/es-spdx-check?label=PyPI)](https://pypi.python.org/pypi/es-spdx-check)
[![Cargo Package](https://badgen.net/static/Cargo/Package/e8ac3b)](https://crates.io/crates/es-spdx-check)

## Overview

Extremely Simple SPDX Check is a utility which can scan source files and
report if valid [SPDX license expressions][spdx-license-nfo] are set.

## Installation

This tool can be installed using [pip][pip], [pipx][pipx] or [cargo][cargo]:

```shell
pipx install es-spdx-check
 (or)
pip install -U es-spdx-check
 (or)
python -m pip install -U es-spdx-check
 (or)
cargo install es-spdx-check
```

## Usage

This tool can be invoked from a command line using:

```shell
es-spdx-check --help
```

To scan the working directory:

```shell
es-spdx-check
```

To scan a specific directory:

```shell
es-spdx-check src/
```

To limit the amount of workers used:

```shell
es-spdx-check --workers $(nproc --ignore=1)
```

Users can exclude directories from a scan using `--exclude`:

```shell
es-spdx-check --exclude tests/
```

The `--include` argument can be used to include any default excluded path.
If a `.esspdxignore` file exists, it can be used to hint directories and
files to exclude or include (`!`-prefixed). For example:

```
# exclude the tests directory
tests/

# allow checking the target directory
!target/

# perform checks on any files with a ".custom" extension
!.custom

# perform checks on files named "CustomFile"
!CustomFile

# ignore any scripts
.sh
```


[cargo]: https://doc.rust-lang.org/cargo/commands/cargo.html
[pip]: https://pip.pypa.io/
[pipx]: https://pipx.pypa.io/
[spdx-license-nfo]: https://spdx.dev/learn/handling-license-info/
