# Attribution

The Design kit is Kition's own code (Apache-2.0, [LICENSE](../LICENSE)). The engine links these libraries,
unmodified; every one is in the kit's WebAssembly module, in the headless `kition-design` executable, or in
both.

| Library | License | What for |
|---|---|---|
| Kition Base: `kition-kit`, `kition-container`, `kition-fontbook`, `kition-office-core`, `kition-headless`, `kition-kit-server` | Apache-2.0 | The kit's document, its file, the fonts, shapes and fills; pinned by commit in `Cargo.toml` |
| harfrust | MIT | Shaping: which letters of a font stand for the words |
| ttf-parser | MIT OR Apache-2.0 | The outlines of letters |
| unicode-bidi | MIT OR Apache-2.0 | The order of right-to-left words |
| unicode-linebreak | Apache-2.0 | Where a line may break |
| icu_segmenter, icu_provider | Unicode-3.0 | Where a Chinese title may break: between words, by a dictionary |
| resvg | Apache-2.0 OR MIT | A page's SVG as pixels |
| usvg, fontdb | Apache-2.0 OR MIT; MIT | Reading SVG |
| hayro | Apache-2.0 OR MIT | Drawing the pages of a PDF |
| krilla, krilla-svg | MIT OR Apache-2.0 | PDF |
| image | MIT OR Apache-2.0 | Reading pictures, writing JPEG |
| qrcodegen | MIT | QR codes |
| serde_json, base64 | MIT OR Apache-2.0 | Commands and their answers |

hayro brings the Foxit standard-14 fonts, for PDFs that do not hold their own, and the Adobe CMap resources, both
BSD-3-Clause, and icu_segmenter its word dictionaries, Unicode-3.0; [NOTICE](../NOTICE) has their licenses. What else these bring with them is in `Cargo.lock`. The tests also use Kition Base's `kition-kit-host` and
`kition-kits`, which are in no build of the kit.

## Fonts

The fonts come from [kition-resources](https://github.com/KitionAI/kition-resources), whose ATTRIBUTION.md has each
file's author, source and SHA-256. None is compiled in and none is in the kit's package: `kit.json` names their
groups, `resources.lock.json` lists each file, and the host lends those a design needs. All are under OFL-1.1;
[NOTICE](../NOTICE) has their copyright lines and the license.

| Family | What for |
|---|---|
| Inter, Noto Sans SC | The default, Latin and Chinese; always with the kit |
| Screen Sans SC, Smiley Sans, Ma Shan Zheng | Chinese headings and signs |
| Nanum Gothic, Shippori Mincho | Korean, Japanese |
| Lora, Source Serif 4, Bricolage Grotesque, JetBrains Mono | Latin headings and text |
