import { readFileSync, writeFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const stableVersion = /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/;
const cargoVersion = /(\[package\][\s\S]*?\nversion\s*=\s*")[^"]+("\s*\r?\n)/;
const lockedVersion = /(\[\[package\]\]\r?\nname = "superclipboard"\r?\nversion = ")[^"]+("\s*\r?\n)/;

function sources(projectRoot) {
  const paths = ['package.json', 'src-tauri/tauri.conf.json', 'src-tauri/Cargo.toml', 'src-tauri/Cargo.lock'];
  return Object.fromEntries(paths.map(path => [path, readFileSync(resolve(projectRoot, path), 'utf8')]));
}

function capturedVersion(text, pattern, name) {
  const match = text.match(pattern);
  if (!match) throw new Error(`Cannot find ${name} version.`);
  return match[0].match(/version\s*=\s*"([^"]+)"/)[1];
}

export function checkVersion(projectRoot = root) {
  const text = sources(projectRoot);
  const pkg = JSON.parse(text['package.json']);
  const tauri = JSON.parse(text['src-tauri/tauri.conf.json']);
  if (!stableVersion.test(pkg.version)) throw new Error('Use a release version such as 0.1.1.');
  const versions = {
    'Tauri config': tauri.version,
    'Cargo manifest': capturedVersion(text['src-tauri/Cargo.toml'], cargoVersion, 'Cargo manifest'),
    'Cargo lockfile': capturedVersion(text['src-tauri/Cargo.lock'], lockedVersion, 'Cargo lockfile'),
  };
  for (const [name, version] of Object.entries(versions)) {
    if (version !== pkg.version) throw new Error(`${name} version ${version} differs from package.json ${pkg.version}. Run pnpm version:set <version>.`);
  }
  const binaryName = `SuperClipboard-${pkg.version}`;
  if (tauri.mainBinaryName !== binaryName) throw new Error(`Expected mainBinaryName ${binaryName}. Run pnpm version:set <version>.`);
  return { version: pkg.version, binaryName };
}

export function setVersion(version, projectRoot = root) {
  if (!stableVersion.test(version)) throw new Error('Use a release version such as 0.1.2.');
  const text = sources(projectRoot);
  const pkg = JSON.parse(text['package.json']);
  const tauri = JSON.parse(text['src-tauri/tauri.conf.json']);
  capturedVersion(text['src-tauri/Cargo.toml'], cargoVersion, 'Cargo manifest');
  capturedVersion(text['src-tauri/Cargo.lock'], lockedVersion, 'Cargo lockfile');
  pkg.version = version;
  tauri.version = version;
  tauri.mainBinaryName = `SuperClipboard-${version}`;
  const updates = {
    'package.json': JSON.stringify(pkg, null, 2) + '\n',
    'src-tauri/tauri.conf.json': JSON.stringify(tauri, null, 2) + '\n',
    'src-tauri/Cargo.toml': text['src-tauri/Cargo.toml'].replace(cargoVersion, `$1${version}$2`),
    'src-tauri/Cargo.lock': text['src-tauri/Cargo.lock'].replace(lockedVersion, `$1${version}$2`),
  };
  for (const [path, contents] of Object.entries(updates)) writeFileSync(resolve(projectRoot, path), contents);
  return checkVersion(projectRoot);
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  try {
    const command = process.argv[2];
    if (command !== 'check' && command !== 'set') throw new Error('Usage: node scripts/version.mjs check | set <version>');
    const result = command === 'set' ? setVersion(process.argv[3]) : checkVersion();
    console.log(`Release ${result.version}: ${result.binaryName}`);
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
