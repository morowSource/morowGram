import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const JSON_INDENT = 2;
const LAST_MINOR_BEFORE_MAJOR_BUMP = 9;
const BUILD_NUMBER_RADIX = 10;

export function parseVersion(version) {
  const parts = version.split('.').map(Number);
  const [major, minor, patch = 0] = parts;

  if (
    parts.length < 2
    || parts.length > 3
    || !Number.isInteger(major)
    || !Number.isInteger(minor)
    || !Number.isInteger(patch)
    || major < 0
    || minor < 0
    || minor > LAST_MINOR_BEFORE_MAJOR_BUMP
    || patch < 0
  ) {
    throw new Error(`Unsupported version: ${version}`);
  }

  return { major, minor, patch };
}

export function formatDisplayVersion(version) {
  const { major, minor, patch } = parseVersion(version);
  return patch ? `${major}.${minor}.${patch}` : `${major}.${minor}`;
}

export function formatBuildNumber(version) {
  const { major, minor } = parseVersion(version);
  return major * BUILD_NUMBER_RADIX + minor;
}

export function bumpVersion(version) {
  const { major, minor } = parseVersion(version);

  if (minor >= LAST_MINOR_BEFORE_MAJOR_BUMP) {
    return `${major + 1}.0.0`;
  }

  return `${major}.${minor + 1}.0`;
}

export function writeProjectVersion(root, version) {
  const { major, minor, patch } = parseVersion(version);
  const normalizedVersion = `${major}.${minor}.${patch}`;
  const displayVersion = formatDisplayVersion(normalizedVersion);
  const buildNumber = formatBuildNumber(normalizedVersion);

  writeJsonVersion(join(root, 'package.json'), (data) => {
    data.version = normalizedVersion;
  });
  writeJsonVersion(join(root, 'package-lock.json'), (data) => {
    data.version = normalizedVersion;
    if (data.packages?.['']) {
      data.packages[''].version = normalizedVersion;
    }
  });
  writeJsonVersion(join(root, 'tauri', 'tauri.conf.json'), (data) => {
    data.version = normalizedVersion;
  });
  writeJsonVersion(join(root, 'tauri', 'tauri.android.conf.json'), (data) => {
    data.bundle ??= {};
    data.bundle.android ??= {};
    data.bundle.android.versionCode = buildNumber;
  });

  const cargoPath = join(root, 'tauri', 'Cargo.toml');
  const cargo = readFileSync(cargoPath, 'utf8');
  if (!/^version = "[^"]+"$/m.test(cargo)) {
    throw new Error(`Missing package version in ${cargoPath}`);
  }
  writeFileSync(cargoPath, cargo.replace(/^version = "[^"]+"$/m, `version = "${normalizedVersion}"`));

  const cargoLockPath = join(root, 'tauri', 'Cargo.lock');
  const cargoLock = readFileSync(cargoLockPath, 'utf8');
  const cargoLockPattern = /(name = "telegram_air"\nversion = ")[^"]+(")/;
  if (!cargoLockPattern.test(cargoLock)) {
    throw new Error(`Missing telegram_air package in ${cargoLockPath}`);
  }
  writeFileSync(
    cargoLockPath,
    cargoLock.replace(cargoLockPattern, `$1${normalizedVersion}$2`),
  );

  writeFileSync(join(root, 'public', 'version.txt'), `${displayVersion}\n`);

  return { version: normalizedVersion, displayVersion, buildNumber };
}

function writeJsonVersion(path, update) {
  const data = JSON.parse(readFileSync(path, 'utf8'));
  update(data);
  writeFileSync(path, `${JSON.stringify(data, undefined, JSON_INDENT)}\n`);
}
