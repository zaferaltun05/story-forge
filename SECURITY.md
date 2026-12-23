# Security — StoryForge

The thing to protect is the manuscript: against loss first, against a harmful file second.

| Threat | Protection |
|---|---|
| Crash or power cut while saving | SQLite transactions with full synchronisation; exports are written to a temporary file and then renamed |
| Text deleted or overwritten by mistake | Versions before large deletions and restores, trash for chapters, ten backups |
| Two windows writing to one book | The open book is locked exclusively |
| Harmful or damaged book file | Application id, format number and an integrity check on opening; chapter content is parsed against a fixed list of elements with depth and size limits |
| Script inside a chapter or an imported file | Content is never inserted as HTML; strict Content-Security-Policy; no remote content |
| Text breaking an EPUB or Markdown file | Everything is escaped on export |
| Page reaching the system | The page can call only the listed commands and has no general access to files, shell or network |

**Limits:** books are not encrypted; anyone who can read your files can read them. The commands that open and export
take the path from the page, which gets it from the Windows file dialog.

Please report vulnerabilities privately through GitHub Security Advisories once the repository is public.

## Reporting

Please use *Report a vulnerability* in the Security tab of the repository, not a public issue. Only the latest version is supported.
