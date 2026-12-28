import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

const dir = new URL('../vendor/', import.meta.url);

test('the vendored app files are byte for byte the pinned ones', () => {
  const readme = readFileSync(new URL('README.md', dir), 'utf8');
  for (const name of ['trailSafety.ts', 'geo.ts']) {
    const bytes = readFileSync(new URL(`alatoo-guard/src/utils/${name}`, dir));
    assert.ok(readme.includes(createHash('sha256').update(bytes).digest('hex')), `${name} was changed`);
  }
});
