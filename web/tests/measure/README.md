# Compare a page with its other sizes

From `web/`, after `pnpm install --frozen-lockfile` and `pnpm engine`, run

```sh
pnpm measure ../target/measure
```

Open `../target/measure/index.html` to compare the original with every size. Click any image to inspect
the full PNG. Each set also has a portable PNG contact sheet. The short teal marks are passes. Long red
marks mean there is a finding. The JSON report includes the display width, rule and evidence, plus the
separate `needsReview` response for each adaptation. An image crop warning alone does not fail a page.

The full run needs [kition-showcase](https://github.com/KitionAI/kition-showcase) beside kition-design.
To measure just one set, give its name after the output directory. Only `showcase` needs that checkout.
Each size comes directly from the same source page. Output omits generated ids, timestamps and local paths.
Use separate output directories and `diff -qr` to check a repeat run.

## Baseline for [issue 1](https://github.com/KitionAI/kition-design/issues/1)

Design 273d497, showcase 737e9f5, Node 24.22.1. Two runs produced identical bytes for all 703 pages,
five sheets, HTML and JSON. The rules below are proposals for review. A passing score cannot tell
whether someone would publish the design.

| Set | Original passes | Eight sizes, passes | Failed with no review flag |
| --- | ---: | ---: | ---: |
| showcase | 6/7 | 13/56 | 7 |
| ready-en | 25/25 | 121/200 | 56 |
| ready-zh | 25/25 | 124/200 | 54 |
| development | 10/10 | 50/80 | 6 |
| held-out | 10/10 | 55/80 | 2 |

- The market awning leaves about 689 points uncovered on the square and 36 on the print poster.
  The square jazz pattern leaves 164 points at either end.
- The coffee banner loses detail on the left (41% to 8%). On the story, part of the name disappears.
  Even on the original, the name in `#C4532F` on `#F1E0CC` has contrast 3.52 to 1. It is not the heading.
- The four wide meetup pages lose detail in the bottom right and have small print. The article and link
  also failed an actual QR read at the proposed display sizes.

## What the numbers mean

The tool uses `file.inspect` and `layer.get` for placement and resolved text, and `file.render` and
`file.export` for the pixels. No rule reads the kit's diagnostics or review flag.

- **Words.** Compare the given copy with visible layers, counting occurrences, digits, case and punctuation.
  Use the original layers for hand-built designs and the supplied plan for ready designs. Rewrapping,
  splitting a title into layers and automatic list counters are allowed. Han characters count individually.
  This does not verify reading order or catch every transposition.
- **Ink.** Export each text alone. Compare its opaque interiors (alpha at least 224) with the image and
  with another render at zero text opacity, then undo. Flag missing ink if more than 5% shows less than
  1.1 to 1 change against the background, or the text overflows. Flag low contrast where more than 2%
  of samples fall below 4.5 to 1, or 3 to 1 for the heading, using relative luminance in sRGB.
  Either test also flags a majority in a two-em cell with at least 16 samples. Fractional edges, effects
  and overlapping text can still need inspection.
- **Size and margins.** Use 12 as the minimum displayed type size. Use a 360 pixel phone for portrait,
  square and story, the poster at 842 points, and half resolution for article, link, video and banner
  (450, 600, 640 and 750 pixels). Ink should leave 4% of the shorter side at each edge.
- **Heading.** Follow the largest original text. Flag a smaller rank or a shift of at least 30% of
  page height. This proxy for reading priority can flag an intentional rearrangement.
- **Across.** Compare the extent of bands and continuous rows in page coordinates. Include clipping,
  allow a row to become a column, and allow one point of rounding.
- **Balance.** Divide the image into 24 by 24 cells, each with 8 by 8 samples. A change of 26 or more
  in a channel between neighbours marks a detailed cell. Flag an outer third or corner ninth with at
  least 12.5% detail originally, now at most 8% and at most one third of its original share.
  Treat this as a prompt to look at intentional white space.
- **Shape.** Compare the aspect ratio of circles and picture boxes within 1%. Pictures may crop without
  distortion, so inspect those changes separately. Decode each QR from the rendered region at display
  scale with jsQR and require the original payload. A software read cannot guarantee a camera read.

## Controls

`pnpm test:measure` runs offline after the engine build. The ten development designs must pass before
damage, fail by the intended rule afterwards and return to identical pixels on undo. The other ten were
set aside until the rules were fixed. Keep reporting them separately. All drawings in these controls
were constructed from original shapes and paths with editing commands, including the picture example.

[Forty public briefs](briefs.json) cover 20 English and 20 Chinese requests. For a later manual evaluation
give the model only the prompt and, when `picture` is true, a matching user-supplied image. Keep the
`words` array for comparison. No model is called by this tool or its tests.
