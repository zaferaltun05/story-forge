<p align="center"><img src="assets/logo.svg" width="88" alt=""></p>
<h1 align="center">StoryForge</h1>
<p align="center">An offline writing studio for novels and stories, where one book is one file you own.</p>
<p align="center"><a href="README.tr.md">Türkçe</a> · <a href="docs/USER_GUIDE.md">User guide</a> · <a href="docs/ARCHITECTURE.md">Architecture</a></p>

![Writing a chapter](docs/screenshots/write-light-en.png)

## Why

A long story is more than its text: who knows what, in which order things happened, which chapter is still a draft. StoryForge keeps the manuscript and that knowledge together, without an account and without a server. It also treats Turkish as a first-class language: `IŞIK` finds `ışık`, and `Elif’in` counts as an appearance of Elif.

## Features

- **Chapter editor** with formatting, autosave, focus mode and four stages from idea to final
- **Earlier versions** of every chapter, compared paragraph by paragraph and restored with one click; deleted chapters go to a trash
- **Characters, places, objects and notes**, with the chapters in which each name occurs
- **Timeline** in story order that marks events told out of order
- **Search** in the whole book by the rules of the book's language
- **Goals**: words per day and per book, days in a row, a twelve-week calendar
- **Export** to EPUB 3, Markdown and TXT; **import** from Markdown and TXT
- **Backups**: a copy each time a book is opened, the ten newest are kept
- English and Turkish, light and dark theme, full keyboard use

| Timeline | World |
|---|---|
| ![Timeline](docs/screenshots/timeline-dark-en.png) | ![World](docs/screenshots/world-light-en.png) |

## Install

Requires Windows 10 or 11, x64, and the WebView2 Runtime, which is part of current Windows versions.

Download the ZIP from the [releases page](https://github.com/zaferaltun05/story-forge/releases), compare it with `SHA256SUMS.txt`, unpack it and start `StoryForge.exe`. Or build the package yourself:

```powershell
git clone https://github.com/zaferaltun05/story-forge.git
cd story-forge
./build.ps1          # tests, then releases/<version>/StoryForge-<version>-win-x64.zip
./build.ps1 -Installer   # also a setup program (Tauri downloads NSIS once)
```

The program is not code-signed, so SmartScreen may show a warning.

**Try it:** choose *Open the sample book* in the library. It contains three chapters, characters and a timeline.

## Development

```powershell
npm ci
npm run dev                          # the program with live reload
cargo test -p storyforge-core        # books, search, import, export
npm test                             # page logic
npm run build -- --no-bundle; npm run test:window   # drives the real window
```

Rust · Tauri 2 · React 19 · TypeScript · TipTap · SQLite. Needs Rust (MSVC) and Node 22+. See [ARCHITECTURE](docs/ARCHITECTURE.md) and [CONTRIBUTING](CONTRIBUTING.md).

## Security and privacy

The program makes no network requests. Books, settings and backups stay on your computer and are **not encrypted**. See [SECURITY](SECURITY.md), [PRIVACY](docs/PRIVACY.md) and the [known limitations](docs/KNOWN_LIMITATIONS.md).

## How it was made

StoryForge was developed with AI coding agents (Claude Code and Antigravity) under human direction. An agent that did not write the code reviewed it; see [docs/REVIEW.md](docs/REVIEW.md).

## Licence

[MIT](LICENSE). Libraries: [THIRD_PARTY_NOTICES](THIRD_PARTY_NOTICES.md).
