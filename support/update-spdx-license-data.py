#!/usr/bin/env python
# SPDX-License-Identifier: BSD-2-Clause
# Copyright jdknight

import configparser
import json
import urllib.request
from pathlib import Path

CONFIG_FILE = 'spdx-license-data.ini'

LICENSE_BASE_URL = 'https://raw.githubusercontent.com/spdx/license-list-data'


def main():
    support_dir = Path(__file__).parent
    root_dir = support_dir.parent
    cfg_file = support_dir / CONFIG_FILE
    spdx_rs_file = root_dir / 'src' / 'spdx.rs'

    cfg = configparser.ConfigParser()
    try:
        # extract license version
        cfg.read(cfg_file)
    except configparser.Error as ex:
        raise SystemExit(f'failed to load configuration: {ex}') from ex
    else:
        license_tag = cfg.get('spdx-license-data', 'version')

        # determine url base for license file
        license_base_url = f'{LICENSE_BASE_URL}/{license_tag}/json/'

        # update license data
        license_ids, license_exceptions = fetch_license_data(license_base_url)

        # update internally tracked license list version
        spdx_version = '.'.join(license_tag[1:].split('.', 2)[:2])

        # rebuild the license files
        with spdx_rs_file.open('w') as f:
            f.write(f'''\
// SPDX-License-Identifier: BSD-2-Clause
// Copyright jdknight
//
// Note: contents of this file is partially auto-generated.
//       (see "support/update-spdx-license-data.py")

/// Version of the SPDX license list being managed.
pub const SPDX_LICENSE_VERSION: &str = "{spdx_version}";

/// A set storing all known valid SPDX-License-Identifier license values.
#[rustfmt::skip]
pub const SPDX_LICENSES_SET: &[&str] = &[
''');

            for license_id in license_ids:
                f.write(f'    "{license_id}",\n')

            f.write(f'''\
];

/// A set storing all known valid SPDX-License-Identifier exception values.
#[rustfmt::skip]
pub const SPDX_EXCEPTIONS_SET: &[&str] = &[
''');

            for license_exception in license_exceptions:
                f.write(f'    "{license_exception}",\n')

            f.write('];\n')


def fetch_license_data(license_base_url):
    license_exceptions = set()
    license_ids = set()

    # download and parse the license and exception data
    with urllib.request.urlopen(license_base_url + 'licenses.json') as f:
        license_data = json.loads(f.read().decode('utf-8'))

    with urllib.request.urlopen(license_base_url + 'exceptions.json') as f:
        exception_data = json.loads(f.read().decode('utf-8'))

    # sanity checks
    assert 'licenses' in license_data
    assert 'exceptions' in exception_data
    lv_key = 'licenseListVersion'
    assert license_data[lv_key] == exception_data[lv_key]

    for entry in license_data['licenses']:
        if not entry.get('isDeprecatedLicenseId', True):
            license_id = entry['licenseId'].strip()
            if license_id:
                license_ids.add(license_id.lower())

    for entry in exception_data['exceptions']:
        if not entry.get('isDeprecatedLicenseId', True):
            license_exception = entry['licenseExceptionId'].strip()
            if license_exception:
                license_exceptions.add(license_exception.lower())

    return sorted(license_ids), sorted(license_exceptions)


if __name__ == '__main__':
    main()
