import { readFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

import { bumpVersion, writeProjectVersion } from './version.mjs';

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const PACKAGE_PATH = join(REPO_ROOT, 'package.json');

const { version: currentVersion } = JSON.parse(readFileSync(PACKAGE_PATH, 'utf8'));
const nextVersion = bumpVersion(currentVersion);
const result = writeProjectVersion(REPO_ROOT, nextVersion);

console.log(`Bumped version ${currentVersion} -> ${result.version} (display ${result.displayVersion}, build ${result.buildNumber})`);
