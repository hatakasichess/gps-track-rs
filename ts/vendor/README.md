# Reference source

Unmodified copies of two files from [AlaToo Guard](https://github.com/hatakasichess/alatoo-guard)
(MIT, see `LICENSE` in the root), taken with `git show` from commit
`9534f07fc2ee97390efbb4184f80b991ea99f023`.

| File | SHA-256 |
|---|---|
| `src/utils/trailSafety.ts` | `d2f426df2882e75b566e8c77c7a67158a0a69522c45866879a640729a8f32689` |
| `src/utils/geo.ts` | `9eb839dbb22752782aa3b416e599f1e4720ce5b267a951b9d92929ccbe20998a` |

Do not edit them. `ts/test/vendor.test.ts` fails if a byte changes. To move to a newer commit, copy the
files again and update the commit and both hashes here.

`geo.ts` also imports the app's translations. The functions ported here never read them, so
`ts/hooks.mjs` replaces that import with an empty object.
