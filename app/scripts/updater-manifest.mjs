// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

// Prints the latest.json of an app release, which the installed apps read to
// update, from the signatures of its installers:
//   node scripts/updater-manifest.mjs <version> <URL of the files> <folder>

import { globSync, readFileSync } from 'node:fs';
import { basename } from 'node:path';

const [version, url, folder] = process.argv.slice(2);

function entry(ending) {
  const files = globSync(`${folder}/*${ending}.sig`);
  if (files.length !== 1) {
    throw new Error(`${files.length} files end in ${ending}.sig in ${folder}, instead of one`);
  }
  return { signature: readFileSync(files[0], 'utf8'), url: `${url}/${basename(files[0], '.sig')}` };
}

const platforms = {
  'windows-x86_64': entry('_x64-setup.exe'),
  'darwin-aarch64': entry('_aarch64.app.tar.gz'),
  'linux-x86_64': entry('_amd64.deb'),
};
process.stdout.write(`${JSON.stringify({ version, platforms }, null, 2)}\n`);
