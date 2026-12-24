`typescript/` holds the client library for TypeScript: the package `kinegraph`, with the types of what the program answers. The page under `ui/` reads it, and is held to the same settings. The root hub holds for both.

## Rules

- **Three files at the root set the rules of all TypeScript:** `tsconfig.base.json` for the compiler, `.oxlintrc.jsonc` for oxlint, and `.prettierrc.yaml` for the layout. A package extends the first, and adds only what it runs on and what it publishes. Held by a reader.
- **Every name is typed, with no way round:** the compiler is strict, and oxlint refuses `any` and an assertion that a value is not null. Held by the checks `tsc` and `lint`.
- **Every exported name states its type,** so that a file's declarations can be written from that file alone. Held by the setting `isolatedDeclarations` in `typescript/kinegraph/tsconfig.json`.
- **TypeScript only checks here:** Node, Vite and vitest strip the types, so a file holds no syntax that cannot be erased. Held by the setting `erasableSyntaxOnly` in `tsconfig.base.json`.
- **`typescript/kinegraph/src/describe.ts` is written from `contracts/schemas/describe.v1.json`,** never by hand. Held by the check `types`.
- **A test file mirrors its module:** `typescript/kinegraph/tests/<module>.test.ts` for `typescript/kinegraph/src/<module>.ts`, and for `typescript/kinegraph/generate.ts`. Held by a reader.
- **A test ends within 4 seconds.** Held by the setting `--testTimeout` in `typescript/kinegraph/package.json`.
- **Prettier lays out every file under `typescript/`,** this one included, but the two that `.prettierignore` names, which a program writes. Held by the check `layout`.
- **Change this file in the change that adds a package, or a rule that is TypeScript's alone.**

## Map

- `typescript/kinegraph/package.json`: the package, its scripts, and its tools at their versions.
- `typescript/kinegraph/generate.ts`: writes the types from the schemas of `contracts/`.
- `typescript/kinegraph/src/`: the modules, and `typescript/kinegraph/tests/` their tests.
- `typescript/kinegraph/release/read.ts`: the release types the program's answer with it, copied beside the built package; `tsc` reads it with the source.

## Commands

Put `target/tools/bin` first on your `PATH`, so that `node` and `pnpm` are the pinned ones.

```sh
cargo xtask verify --member typescript  # every check of the member
pnpm --dir typescript/kinegraph install --frozen-lockfile  # once, and when the lock file changes
pnpm --dir typescript/kinegraph run test tests/describe.test.ts  # one file's tests
typescript/kinegraph/node_modules/.bin/prettier --write typescript  # lays the files out
pnpm --dir typescript/kinegraph run generate  # writes the types again
```
