// testdata/golden.jsonl lets `cargo test` run without Node. This checks that it still matches the generator.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { withinTolerance } from '../src/compare.ts';

const at = (path: string) => fileURLToPath(new URL(`../../${path}`, import.meta.url));
const lines = (path: string) => readFileSync(path, 'utf8').trim().split('\n').map((l) => JSON.parse(l));

test('the golden file is what the generator writes', () => {
  const dir = mkdtempSync(join(tmpdir(), 'golden-'));
  try {
    const out = join(dir, 'new.jsonl');
    execFileSync(process.execPath, [
      '--import', new URL('../hooks.mjs', import.meta.url).href,
      at('ts/src/write-cases.ts'), '--tracks', '21', '--seed', '2026', '--out', out
    ]);
    const golden = lines(at('testdata/golden.jsonl'));
    const fresh = lines(out);
    assert.equal(fresh.length, golden.length);
    fresh.forEach((c, i) => {
      const g = golden[i];
      // Expected values may move in the last bits with another Node version; inputs may not.
      if (c.type === 'track') {
        assert.deepEqual(c.polyline, g.polyline);
        assert.ok(withinTolerance(g.expected, c.expected));
        c.queries.forEach((q: any, k: number) => {
          const allowed = [g.queries[k].expected, ...(g.queries[k].alternatives ?? [])];
          assert.ok(allowed.some((e) => withinTolerance(e, q.expected)), `track ${c.id} query ${k}`);
        });
      } else if (c.type === 'sun') {
        assert.ok(withinTolerance(g.expected, c.expected));
      } else {
        assert.deepEqual(c, g);
      }
    });
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
