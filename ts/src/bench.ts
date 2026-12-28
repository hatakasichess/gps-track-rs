/**
 * Runs both speed tests in turn, compares their sums and writes medians.
 *
 *   cargo build --release --example bench
 *   npm run bench -- <path to the built example> results/speed.json
 */
import { execFileSync } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { cpus, release, tmpdir, totalmem } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { benchData } from './bench-data.ts';

const [rustProgram, out] = process.argv.slice(2);
if (!rustProgram) throw new Error('give the path of the built Rust example');

const ROUNDS = 10; // Rust and TypeScript take turns, each time in a new process
const SETTINGS = { warmUpMs: 300, samples: 5, sampleMs: 30 };

type Output = Record<string, { sum: number; nsPerCall: number[] }>;
const quantile = (sorted: number[], q: number) => sorted[Math.round((sorted.length - 1) * q)];
const digits = (x: number) => Number(x.toPrecision(3));
const describe = (ns: number[]) => {
  const s = [...ns].sort((a, b) => a - b);
  return { medianNs: digits(quantile(s, 0.5)), p10Ns: digits(quantile(s, 0.1)), p90Ns: digits(quantile(s, 0.9)) };
};

const dir = mkdtempSync(join(tmpdir(), 'bench-'));
try {
  const file = join(dir, 'data.json');
  writeFileSync(file, JSON.stringify(benchData()));
  const settings = [file, ...Object.values(SETTINGS).map(String)];
  const run = (program: string, args: string[]): Output =>
    JSON.parse(execFileSync(program, [...args, ...settings], { encoding: 'utf8', maxBuffer: 1e8 }));
  const hooks = new URL('../hooks.mjs', import.meta.url).href;
  const tsProgram = fileURLToPath(new URL('./bench-ts.ts', import.meta.url));

  const ts: Output = {};
  const rust: Output = {};
  const add = (all: Output, part: Output) => {
    for (const [name, r] of Object.entries(part)) {
      (all[name] ??= { sum: r.sum, nsPerCall: [] }).nsPerCall.push(...r.nsPerCall);
    }
  };
  for (let round = 0; round < ROUNDS; round++) {
    const both = [() => add(ts, run(process.execPath, ['--import', hooks, tsProgram])), () => add(rust, run(rustProgram, []))];
    for (const one of round % 2 ? both.reverse() : both) one();
  }

  const sameSum = (name: string, a: number, b: number) => {
    if (!(Math.abs(a - b) <= 1e-9 * Math.abs(a))) throw new Error(`${name}: different results, ${a} and ${b}`);
  };
  const work = Object.fromEntries(
    Object.keys(ts).map((name) => {
      sameSum(name, ts[name].sum, rust[name].sum);
      const typescript = describe(ts[name].nsPerCall);
      const rustTimes = describe(rust[name].nsPerCall);
      return [name, { typescript, rust: rustTimes, timesFaster: digits(typescript.medianNs / rustTimes.medianNs) }];
    })
  );
  // Only Rust has this version, so it is compared with the plain Rust one and not with TypeScript.
  const improved = Object.fromEntries(
    Object.keys(rust)
      .filter((name) => name.startsWith('MeasuredTrack'))
      .map((name) => {
        const plain = rust[name.replace('MeasuredTrack', 'trackProgress')];
        sameSum(name, plain.sum, rust[name].sum);
        const times = describe(rust[name].nsPerCall);
        return [name, { rust: times, timesFasterThanPlainRust: digits(describe(plain.nsPerCall).medianNs / times.medianNs) }];
      })
  );
  const report = {
    cpu: cpus()[0].model.trim(),
    memoryGB: Math.round(totalmem() / 2 ** 30),
    os: `${process.platform} ${release()}`,
    node: process.version,
    rustc: execFileSync('rustc', ['--version'], { encoding: 'utf8' }).trim(),
    method: { rounds: ROUNDS, ...SETTINGS, samplesPerSide: ROUNDS * SETTINGS.samples },
    work,
    improved
  };
  const text = `${JSON.stringify(report, null, 2)}\n`;
  if (out) writeFileSync(out, text);
  process.stdout.write(text);
} finally {
  rmSync(dir, { recursive: true, force: true });
}
