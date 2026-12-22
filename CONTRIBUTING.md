# Contributing

1. Install Rust (MSVC toolchain) and Node 22+, then run `npm ci`.
2. `cargo test -p storyforge-core`, `cargo clippy --workspace --all-targets` and `npm test` must pass without warnings.
3. For changes in the interface build with `npm run build -- --no-bundle` and run `npm run test:window`. It uses a temporary folder and never opens your books.
4. Rules about books belong in `crates/core`, which knows nothing about windows. Return an error key, not a sentence; the page translates it.
5. Add every text in **both** languages in `src/i18n.ts`; the compiler reports a missing one.
6. A change to the tables of a book raises `FORMAT` and needs a migration with a test.
7. After changing dependencies run `node tools/notices.mjs`.

Please do not attach a private manuscript to a bug report. The sample book is usually enough to show a problem.
