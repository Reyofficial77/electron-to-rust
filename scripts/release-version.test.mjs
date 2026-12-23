import test from 'node:test';
import assert from 'node:assert/strict';
import { nextVersion, parseVersion } from './release-version.mjs';

test('starts at the package version and increments the latest patch', () => {
  assert.equal(nextVersion('0.1.0', []), '0.1.0');
  assert.equal(nextVersion('0.1.0', ['v0.1.9', 'v0.1.10', 'other']), '0.1.11');
});

test('honors a newer package version and reuses a tag on a rerun', () => {
  assert.equal(nextVersion('0.2.0', ['v0.1.9']), '0.2.0');
  assert.equal(nextVersion('0.1.0', ['v0.1.0', 'v0.1.1'], ['v0.1.0']), '0.1.0');
});

test('ignores prerelease tags and rejects invalid versions', () => {
  assert.equal(nextVersion('1.0.0', ['v2.0.0-rc.1']), '1.0.0');
  assert.equal(parseVersion('not-a-version'), null);
  assert.throws(() => nextVersion('bad', []));
});
