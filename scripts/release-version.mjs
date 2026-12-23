import { execFileSync } from 'node:child_process';
import { appendFileSync, existsSync, readFileSync, writeFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';

export function parseVersion(value) {
  const match = /^(\d+)\.(\d+)\.(\d+)$/.exec(value);
  if (!match) return null;
  const parts = match.slice(1).map(Number);
  return parts.every(Number.isSafeInteger) ? parts : null;
}

function compare(a, b) {
  for (let i = 0; i < 3; i++) {
    if (a[i] !== b[i]) return a[i] > b[i] ? 1 : -1;
  }
  return 0;
}

export function nextVersion(base, tags, headTags = []) {
  const baseline = parseVersion(base);
  if (!baseline) throw new Error('Invalid package version');
  const head = headTags.filter(t => t.startsWith('v') && parseVersion(t.slice(1)))
    .map(t => t.slice(1)).sort((a, b) => compare(parseVersion(b), parseVersion(a)))[0];
  if (head) return head;
  const latest = tags.filter(t => t.startsWith('v') && parseVersion(t.slice(1)))
    .map(t => parseVersion(t.slice(1))).sort((a, b) => compare(b, a))[0];
  if (!latest || compare(baseline, latest) > 0) return base;
  if (!Number.isSafeInteger(latest[2] + 1)) throw new Error('Patch version overflow');
  return [latest[0], latest[1], latest[2] + 1].join('.');
}

function readJson(path) { return JSON.parse(readFileSync(path, 'utf8')); }
function writeJson(path, value) { writeFileSync(path, JSON.stringify(value, null, 2) + '\n'); }

function applyVersion(version) {
  if (!parseVersion(version)) throw new Error('Invalid release version');
  const pkg = readJson('package.json');
  pkg.version = version;
  const lock = readJson('package-lock.json');
  lock.version = version;
  if (lock.packages?.['']) lock.packages[''].version = version;
  const config = readJson('src-tauri/tauri.conf.json');
  config.version = version;
  const cargoPath = 'src-tauri/Cargo.toml';
  const cargo = readFileSync(cargoPath, 'utf8');
  const updated = cargo.replace(/^version\s*=\s*"[^"]+"/m, 'version = "' + version + '"');
  if (updated === cargo && !cargo.includes('version = "' + version + '"')) throw new Error('Cargo package version not found');
  writeJson('package.json', pkg);
  writeJson('package-lock.json', lock);
  writeJson('src-tauri/tauri.conf.json', config);
  writeFileSync(cargoPath, updated);
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  if (process.argv[2] === 'plan') {
    const git = (...args) => execFileSync('git', args, { encoding: 'utf8' }).trim().split(/\r?\n/).filter(Boolean);
    const version = nextVersion(readJson('package.json').version, git('tag', '--list', 'v*'), git('tag', '--points-at', 'HEAD'));
    if (process.env.GITHUB_OUTPUT) appendFileSync(process.env.GITHUB_OUTPUT, 'version=' + version + '\n');
    console.log(version);
  } else if (process.argv[2] === 'apply') {
    applyVersion(process.argv[3]);
  } else {
    throw new Error('Usage: node scripts/release-version.mjs plan | apply VERSION');
  }
}
