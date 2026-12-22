# Architecture

```
page (React, TipTap)  ──commands──►  src-tauri  ──►  crates/core  ──►  book.storyforge (SQLite)
src/                                 thin shell      all rules
```

| Part | Responsibility |
|---|---|
| `crates/core/book` | One open book: chapters, versions, trash, world, timeline, search, daily counts, backups |
| `crates/core/document` | Chapter content. Reads the editor's JSON into Rust types; unknown content is an error, not a silent loss |
| `crates/core/text` | Word count, Turkish-aware search, name detection with suffixes |
| `crates/core/export`, `import` | EPUB 3, Markdown, TXT |
| `src-tauri` | Commands, the lock around the open book, settings, window |
| `src/Write.tsx` | Editor and autosave |
| `src/logic.ts` | Pure functions: comparison, order of events, calendar |

## Decisions

- **One book, one SQLite file.** A writer can copy, move and back up a book like any document. Transactions protect it.
- **The core has no window code**, so its tests need none and run in about a second.
- **Autosave is a queue.** Each save waits for the one before, so older text can never overwrite newer text. Leaving a
  chapter and closing the window wait for the queue.
- **Exclusive lock** instead of merging. Two windows on one manuscript are a mistake, not a feature.
- **Own EPUB writer.** The needed part of the format is small, and there is no external converter to install.
- **Errors carry a key and a detail.** The page has the sentence in both languages.

## Tests

Core tests use real files in temporary folders. `tests/window/smoke.mjs` starts the real program, types, drags, closes
and reopens it, and checks contrast, clipped text and names of controls on every screen in two languages, two themes and
two window sizes.
