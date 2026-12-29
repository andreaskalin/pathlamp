# An image file becomes a bitmap within limits

As a reader of files that others wrote
I want an image to be decoded within limits of time and memory
so that a small hostile file cannot take my machine.

## Refinement

* Split from images-in-the-terminal on 2026-12-28, when it was checked against the code: 5 points had become 24.
* In pathlamp-draw, behind the feature `pictures`: bytes, and a box in pixels, to a PNG as the pictures of formulas are.
* **Decoders (the orchestrator, 2026-12-28):** `png`, `gif`, `image-webp` and `zune-jpeg` by themselves, the last without its SIMD, which is the only part with `unsafe`. The crate `image` has one door for all, but its `max_alloc` is no limit on memory: its JPEG looks at the width and height only and its WebP at nothing. If the glue turns out larger than the four calls, a scaler and the turns of EXIF, the writer stops and says so.
* **Limits:** 64 MB a file, 16,384 pixels a side, 40 megapixels. A progressive JPEG keeps its coefficients: some 360 MB at the worst by reckoning, to be measured. **Measured 2026-12-29:** 439 MiB; the worst is a sequential JPEG of four inks in four scans, 724 MiB. The limit is 896 MiB beside the file.
* **WebP (the orchestrator, 2026-12-29, after the review):** the library has no limit on its tables of codes and takes chunks from places where the standard has none, so a file is judged by its form before the library sees it: what is not as the standard says is refused. A lossless chunk or one of compressed alpha of more than 1.5 MiB is refused; the costliest files built by hand took 787 MiB at that size, 926 at 2 MiB. A large lossless photograph as WebP therefore stays text.
* A JPEG of more than 30 scans is refused: one of 100 took 5 s.
* The turn of EXIF is read in pathlamp-fs (`turn` in image.rs, private today), which pathlamp-draw cannot use: it is made public there and given to pathlamp-draw with the bytes.
* A panic of a decoder is caught, as for formulas. Scaled down to the box, never up. Alpha is kept. The first frame of an animation. 16 bits become 8, CMYK becomes RGB.
* The licences of what comes in are read (`moxcms` and its kind are not needed without `image`), and THIRD-PARTY.md has them.

## Acceptance criteria

- [x] Each format in its kinds (grey, palette, alpha, 16 bits, interlaced, progressive, CMYK, animated, all turns of EXIF) gives the pixels expected.
- [x] Damaged files, 2,000,000,000 pixels a side, a small file that unpacks to 1 GB and a progressive JPEG at the limit give an answer or a reason, within a limit of memory of 896 MiB and tested in a process of its own.
- [x] A bitmap is never larger than its box nor than the image, and keeps its proportions to a pixel: a property.
- [x] The time for 12 megapixels and the growth of the binary are measured and written here; `cargo deny check` passes.

## Execution notes

* **Crates:** pathlamp-draw.
* **Depends on:** which-image-may-open (the turns of EXIF).
* **Commands:** none new.
* **Points:** 5.
* **One implementer**, test-first (P129).
* **Model:** sonnet: well specified.

## As built

* pathlamp-draw `image_bitmap(bytes, turn, room)` gives a PNG that fits the room, or why not; pathlamp-fs `image_shape_in` gives the size and the turn from the header.
* image/webp.rs judges the form of a WebP before the library sees it; image/scale.rs averages over areas; image/codec.rs is the only module that names the decoders (`png`, `gif`, `image-webp`, `zune-jpeg` 0.5.18).
* The PNG is not padded to whole cells, and a room has at most 4,096 pixels a side.
* A cut JPEG gives a picture, other cut files do not.

**Measured,** release: 12 megapixels to 1,700 x 850 as JPEG 123 ms, PNG 123 ms, WebP 324 ms, of which some 74 for the scaling. The costliest files found: 787 MiB (WebP with alpha), 729 (JPEG of four inks in four scans), 217 (PNG), 103 (GIF); up to 2.2 s, and one WebP 4.9 s on a loaded machine. The binary grows by 847 kB.

**Verified** 2026-12-29 by the orchestrator: the diff of the sources read; `red` proven for ten red commits. `ci --affected` of both stories together ran everything at 469febd98: 14,208 passed, and one test of xtask failed, which said that the build has no decoder of images; it was brought up to date, and all steps after the tests passed (4bfeb476).
An opus review got past the limits of WebP in three ways; since then the form is judged, and its second round found nothing in four million random files, where the same attack on the code before found 24. 308 files have the pixels of Pillow. 633 ordinary WebP files are taken.
