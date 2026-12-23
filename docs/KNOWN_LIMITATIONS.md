# Known limitations

- Built and tested on Windows 11 x64 only.
- No images, footnotes, tables or links in chapters. No cover image in the EPUB.
- No DOCX or PDF export. Markdown can be converted with other tools.
- EPUB files are checked by our own tests, not by EPUBCheck. Run it before sending a file to a shop.
- Names are found by spelling. A character called `Deniz` is also found where the word means the sea.
- Books are not encrypted and not synchronised. Do not open one book on two computers through a cloud folder at once.
- The date library `chrono` is listed as no longer maintained ([RUSTSEC-2026-0543](https://rustsec.org/advisories/RUSTSEC-2026-0543.html)). This is not a known vulnerability; a later version will replace it.
- Not code-signed.
