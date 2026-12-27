# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project
adheres to [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [2.15.1] - 2026-12-28

### Fixed

- Auto-detect native two-line SBV files (timestamps on one line, cue text on the next) in `detect_format`, `parse -`, and `detect`, matching the existing parser support.

## [2.15.0] - 2026-12-15

### Added

- Added explicit SAMI style/class, SCC control stream/header, EBU STL block-extension, and SubViewer header loss checks with independent fixtures.
- Added SubViewer source precision auditing and clarified report completeness for known approximations and drops.
- Added format capabilities and opt-in conversion reports with strict refusal of losses and unverified projections.
- Added `convert --dry-run` for previews without file writes and exact text/timing counts in conversion reports.
- Strict conversion accepts verified plain SBV, MicroDVD, MPL2, Spruce, LRC and segment-only Whisper sources. Whisper submillisecond rounding is reported.
- Added read-only QC reports with guideline overrides, minimum gaps and shot guards.
- Added a reproducible six-case synthetic sync benchmark with CI verification.

### Changed

- QC evaluates gaps chronologically while preserving original cue indices and skips non-intersecting shot guards with a binary search.
- Added individual format Clippy checks to CI and fixed single-variant builds for MicroDVD, SubViewer, SAMI, LRC and SCC.
- CLI convert writes native EBU STL bytes and shifts grouped LRC timestamps. Fixed CLI compilation without TTML-family and Whisper features.

### Fixed

- SRT conversion now omits ASS/SSA comments and drawing commands, resolves overrides to visible dialogue, and decodes WebVTT entities. WebVTT shifts keep interleaved NOTE blocks in place.
- Reports distinguish equivalent changes (`converted`) from losses. Strict mode accepts verified equivalents.
- QC now checks the longest line with or without a guideline preset. Legacy validation keeps its original limits.
- Audited conversion reports SRT coordinates, unconsumed lines, and ambiguous SBV records. Best-effort keeps native SBV continuation lines and strict mode rejects them before writing.
- Fixed SubViewer-only and SAMI + SRT builds. Audit SAMI class attributes with spaces around the equals sign. Removed the EBU STL position claim because the writer uses fixed placement.

## [2.14.0] - 2026-12-15

> Theme: 规范深度与证据（v2.14 of the [post-2.13 roadmap](docs/superpowers/specs/2026-12-15-post-2.13-roadmap-design.md)）。
> Depth and evidence for existing WebVTT / TTML-family / ASS-SSA support; no new formats.

### Added

- **Lossless-preserving WebVTT document API**: `vtt::parse_document` and
  `vtt::to_string_document` keep `STYLE` / `REGION` / `NOTE` blocks and
  arbitrary cue identifiers through a VTT → document → VTT round trip
  (`vtt::VttDocument`, `VttBlock`, `VttCue`). The legacy header + cues API
  remains available and unchanged.
- **WebVTT document conversions**: `VttCue::to_subtitle` and
  `VttDocument::to_subtitle_file` provide the legacy best-effort styled
  view without dropping the source blocks from the document.
- **Structured WebVTT cue text**: `VttCue::text_tree` returns a
  `VttCueText` tree that preserves class names, language and voice
  annotations, ruby text, cue timestamps, and entities. It can serialize
  back with `to_vtt_string` or flatten with `to_plain_text`.
- **Section-preserving ASS/SSA documents**: `ass::AssDocument::parse`
  keeps all source sections and lines, including unknown sections,
  comments, attachments, and raw override tags, so ASS/SSA → document →
  ASS/SSA does not drop data outside the common `Subtitle` model.
  `section`/`section_mut` plus `Display` support raw edits;
  `to_subtitle_file` returns the legacy parsed view.
- **TTML document root metadata**: `ttml::TtmlDocument::parse` retains root
  attributes (`xml:lang`, `ttp:profile`, namespace declarations) and can
  serialize them back with `Display`; `language()` / `profile()` expose
  the two common metadata values. Writer no longer invents
  `xml:lang="en"` for document-based round trips.
- **More IMSC 1.1 Text static checks**: `validate --imsc` now also flags
  `tts:origin` + `tts:position` together, tick-metric time expressions
  without `ttp:tickRate`, and regions without `tts:extent`.
- **TTML head metadata preservation**: `ttml::TtmlDocument::parse` retains
  `<metadata>` blocks (for example `ttm:agent` definitions) and writes
  them back into the generated `<head>`. Style and layout elements remain
  canonicalized from parsed cue properties rather than copied byte-for-byte.
- **Conformance fixture harness**: `tests/conformance/` contains a small
  provenance-tracked WPT WebVTT fixture set (BSD-3-Clause, source and
  revisions recorded), and CI now runs `cargo test --test conformance`.
  Current selected cases: `ids.test` and `header-garbage.test`.

### Changed

- **Dependency refresh**: `cargo update` plus `Cargo.toml` minimum
  requirements aligned to the lockfile. `quick-xml` 0.41 → 0.42 (TTML parser
  migrated to its string-based API) and `criterion` 0.7 → 0.8.2; MSRV raised
  to Rust 1.86, required by both. `encoding_rs` and `proptest` remain on the
  newest Rust 1.86-compatible releases (their latest requires Rust 1.88).

### Fixed

- **iTT writer now declares the IMSC1 profile**: `itt::to_string` emits
  `xmlns:ttp` and `ttp:profile="http://www.w3.org/ns/ttml/profile/imsc1"`,
  so written iTT is detected as iTT after a parse/serialize round trip.
- **DFXP writer emits DFXP namespaces**: `dfxp::to_string` now writes the
  DFXP 1.0 root and styling namespaces instead of the generic TTML ones,
  so its output is detected as DFXP after a round trip.
- **Legacy WebVTT parsers skip STYLE/REGION blocks**: the eager and
  streaming parsers no longer treat a `STYLE` or `REGION` line as a cue
  identifier and fail on its following lines.
- **WebVTT cue-identifier edge cases**: a line such as `-->` or `foo-->`
  that is not a valid timing line is treated as a cue identifier instead
  of a hard parse error; `VttDocument` also preserves leading/trailing
  whitespace in identifiers.

## [2.13.0] - 2026-10-31

> Theme: broadcast deep formats (v2.13 of the [2026-10-31 roadmap](docs/superpowers/specs/2026-10-31-v3-ambition-roadmap-design.md)).

### Added

- **IMSC 1.1 profile validation**: `validate --imsc` checks TTML-family
  documents against the W3C IMSC 1.1 text-profile constraints that are
  checkable statically (grounded in the Recommendation text): required
  `xml:lang` on `<tt>`, media timebase, frame expressions require
  `ttp:frameRate`, strictly negative lengths prohibited outside
  `tts:disparity`/`tts:textShadow`, `tts:textShadow` ≤ 4 shadows, and
  rh/rw root-container-relative unit direction. Two new
  `ValidationIssue` variants (`ImscMissingAttribute`, `ImscProhibited`).
- **EBU-TT-D read support**: EBU-TT-D documents are valid TTML with the
  `urn:ebu:tt` metadata namespace — they parse and convert through the
  TTML path, and the IMSC validation applies to them (golden read
  tests in tests/ebu_tt_d.rs).

### Deferred

- **MCC (MacCaption) read**: the three real samples collected
  (comcast/caption-inspector test media) are CEA-708 VANC payloads —
  correct decoding needs the MCC run-length alphabet plus
  ANC/CDP/DTVCC three-layer parsing (research notes preserved in the
  roadmap spec §2.13). Deferred to v2.13.1/v3.0.

## [2.12.0] - 2026-10-31

> Theme: intelligent timing (v2.12 of the [2026-10-31 roadmap](docs/superpowers/specs/2026-10-31-v3-ambition-roadmap-design.md) — the release that separates subtitler from every other subtitle crate).

### Added

- **`subtitler sync` — anchor-based automatic synchronization** (alass
  approach, text + time only, no audio decoding): matches cues 1:1 by
  normalized text similarity within a time window, then fits
  **piecewise-affine offsets** over the anchors with an L2 dynamic
  program — constant shifts, framerate drift and multi-part offset
  jumps all fall out of one algorithm. `SyncOptions`/`SyncSegment`/
  `SyncReport` (serde) expose the knobs and the result; the report
  prints human-readable or `--json`.
  *Acceptance vs alass-cli 2.0.0* on a 4%-drift 40-cue fixture: worst
  cue error **1 ms** (alass: 272 ms — piecewise-constant residuals);
  divergence 273 ms, within the ±1-cue bar.
- **Karaoke**: ASS `\k`/`\kf`/`\ko` tags parse into
  `TextPart.karaoke` (`KaraokeSpan`: kind + centiseconds); LRC output
  emits **enhanced word-level lines** (`[mm:ss.xx]syllable…`) when a
  cue's segments all carry karaoke timing. ASS→ASS keeps `\k` tags
  byte-exact via the raw text field.
- **Timeline operators**: `stretch_timeline(scale, anchor)` (anchor-
  based affine transform for framerate-mismatch repair),
  `snap_to_shot_changes(cuts, tolerance)` (move boundaries within
  tolerance of an EDL shot cut exactly onto it, duration stays
  positive), and `split_overlong(max_ms)` (equal pieces, text at word
  boundaries — unlike `enforce_max_duration`, nothing is lost). All
  three are PipelineOps and `subtitler edit` flags.
- **`PipelineOp::AutoSync`** (reference file on disk; no-op on wasm32)
  with a builder method.

## [2.11.1] - 2026-10-31

### Fixed (packaging)

- **The v2.11.0 GitHub Release was never created**: the release run was
  cancelled when its `aarch64-apple-darwin` build job was refused by the
  macos-14 runner image brownout (retiring 2026-11-02). `dist` config
  now lives in `dist-workspace.toml` (the file dist 0.31 reads) with the
  arm64 macOS runner pinned to `macos-15`; crates.io was unaffected
  (2.11.0 is live there), and this release restores the binary artifacts.

## [2.11.0] - 2026-10-31

> Theme: debt & foundations (v2.11 of the [2026-10-31 roadmap](docs/superpowers/specs/2026-10-31-v3-ambition-roadmap-design.md)).

### Fixed

- **SSA v4.00 files parsed to zero subtitles**: style and dialogue
  parsers hard-coded the ASS V4+ field order, so every line of a
  well-formed SSA file ([V4 Styles], Marked-first dialogues with Text
  in the middle) silently failed to match. Parsing is now driven by
  each section's `Format:` line: `TertiaryColour` maps to the outline
  slot, SSA's 0/1 bold flags are honoured, `Text` may contain commas,
  and the missing `Style` column maps `Name` to the actor.
  `detect_format` returns `Format::Ssa` for plain `V4 Styles` files
  (previously `Ass`); without the `ssa` feature they still detect as
  `Ass`, matching what parse constructs.
- **Only the `srt` feature subset compiled its tests**: with any other
  feature combination, tests, examples and lib tests failed with ~100
  unresolved `Format` variants and module paths. All test targets,
  examples (content-derived `required-features`) and the benchmark are
  now feature-gated; `cargo test --all-targets` and clippy pass under
  14 verified feature combinations, and the CI test/clippy matrices
  run `--all-targets` on `srt` and `dfxp,ttml`.
- **The `ssa` feature alone never compiled** (its dispatch referenced
  the `ass` module). `ssa` now implies `ass`, reflecting that SSA is
  implemented by the ass module.

### Added

- **`normalize --fix-tags`**: repair malformed `<i>/<b>/<u>` inline
  tags (collapse whitespace inside brackets, close unclosed tags, drop
  orphan closers). Part of `--all`.
- **`normalize --translit-cyr`**: transliterate Cyrillic to Latin
  (ISO 9-style, per-character, initial capital preserved).
- **Fuzz targets** for the four riskiest parsers (`parse_any`,
  `parse_ttml`, `parse_ass`, `parse_scc`) plus a weekly scheduled CI
  fuzz job (60s per target, non-blocking).
- **CI `wasm-test` job**: runs the `src/wasm.rs` wasm-bindgen test
  suite (7 tests) in node with the Cargo.lock-matched
  wasm-bindgen-cli; all integration tests are wasm32-gated.

### Changed

- **proptest round-trip strategy** expanded from ASCII+Latin-1+CJK to
  Katakana, Hangul, Hebrew (RTL stress), combining diacritics and
  emoji; 150k local cases green.

## [2.10.0] - 2026-10-29

### Added

- **Opt-in `cli` feature** (PR #8, by @huou07): `clap` and
  `tracing-subscriber` moved behind an opt-in `cli` feature that stays in
  `default` — `cargo install subtitler` is unchanged, but library
  consumers building with `default-features = false` no longer compile the
  CLI dependency tree (−22 packages for `--no-default-features
  --features srt,vtt`).

### Fixed

- **TTML background vocals glued to the main text** (issue #9, PR #10):
  flattening `<span ttm:role="x-bg">` regions (Apple Music lyrics
  convention) into `text`/`text_parts` — and any format converted from
  them, e.g. LRC — joined the two voices with no separator when the
  source carried no whitespace (`Ahahahaha(Oh, you like that?)`). The
  parser now inserts one space before the first text of an `x-bg` region
  when the preceding text does not already end in whitespace; inline
  styling spans are unaffected, existing whitespace is never doubled,
  and TTML round trips stay stable.

## [2.9.0] - 2026-10-02

### Added

- **[Subtitle Workbench](https://subtitle-rs.github.io/subtitle-format-conversion/)**:
  an online, fully client-side subtitle converter/demo built on this crate
  compiled to WebAssembly (README now links it).
- **Cue positioning model (`CuePosition`)**: `Subtitle` gains
  `position: Option<CuePosition>` with `x`/`y` (percent of the video frame),
  `h_align: HorizontalAlign` and `v_align: VerticalAlign`, plus a
  `with_position` builder. Format-neutral: maps from ASS `\an`/`\pos` and
  TTML regions/`tts:textAlign`/`tts:displayAlign`.
- **ASS positioning parsing**: override tags `\pos(x,y)`, `\move` (collapsed
  to its start point) and `\an1`-`\an9` are now mapped into
  `Subtitle::position`; `\pos` pixel coordinates are converted via
  `PlayResX`/`PlayResY` (spec default 384x288). Style-level Alignment is
  honored, with cue-level `\an` taking precedence. Style margins are not
  modeled (aligned cues land in the top/middle/bottom band).
- **TTML layout output**: `ttml::to_string` now emits `<head><layout>` with
  `<region>` elements — one band region per used vertical alignment, one
  deduplicated `posN` region per explicit position — and references them
  from each `<p>` together with `tts:textAlign`. ASS → TTML conversion now
  preserves `\pos`/`\an` placement instead of dropping every cue to the
  default region.
- **TTML layout parsing**: the TTML parser reads `<layout><region>`
  (`tts:origin` in `%`, `tts:displayAlign`, `tts:textAlign`) and
  `tts:textAlign` on `<style>`/`<p>` back into `Subtitle::position`, so
  TTML alignment survives a roundtrip.
- **ASS shadow-color promotion**: `parse_ass_tags` now tracks `\alpha`/
  `\1a` (primary alpha) and `\4c`/`\4a` (shadow color/alpha). When the
  primary channel is effectively invisible (alpha >= 0xF0 — the common
  typesetting trick where the visible color lives in the shadow channel),
  the static shadow color is promoted to the text color instead of
  rendering white. Colors inside `\t(...)` transforms remain skipped; the
  initial keyframe is what gets promoted.
- **Resolved cue-level styling (`StyleProps`)**: `Subtitle` gains
  `style_props: Option<StyleProps>` (font family, font size, color, bold,
  italic, underline) alongside the existing `style` name. The TTML parser
  resolves `<style>` definitions (including `style`-attribute inheritance
  chains) and direct `tts:*` attributes on `<p>` into it; the ASS parser
  resolves each subtitle's style name against the document's styles
  (converting `&HAABBGGRR` colors to `#RRGGBB`).
- **ASS/SSA `[Fonts]` section support**: embedded fonts (uuencoded TTF/OTF
  payloads) are now parsed into the new public `AssData.fonts` field
  (`Vec<AssFont>`, name + decoded binary data) and written back by
  `ass::to_string` / `ass::write_stream`. Malformed `fontname`/payload lines
  are skipped; round-trip preserves fonts.

### Changed

- **Breaking**: `ass::to_string` and `ass::write_stream` gained a
  `fonts: &[AssFont]` parameter to emit the `[Fonts]` section. Pass `&[]` if
  you don't use embedded fonts. See MIGRATION.md for before/after.
- **TTML styling output**: `ttml::to_string` now emits a `<head><styling>`
  block with one `<style>` element per unique `StyleProps` set and
  references it from each `<p>`, so TTML styles survive a roundtrip.
  ASS → TTML conversion now carries font family and friends. TTML span
  output also writes `tts:fontWeight`/`tts:fontStyle`/`tts:textDecoration`
  (previously only `tts:color` was emitted).

### Fixed

- **TTML output dropped invisible/duplicate cues**: `ttml::to_string` now
  skips cues with no visible text (ASS `\p1` vector-drawing events became
  thousands of empty `<p></p>` elements) and keeps only the last of any
  cues sharing identical (start, end, visible text, position) — ASS
  glow/shadow passes are layered duplicates of one glyph, and TTML `<p>`s
  in a region flow as stacked lines, so both copies rendered every line
  twice.
- **TTML output garbled ASS crossfades**: consecutive typeset lines
  crossfade with `\fad` — the old line fades out while the new one fades
  in at the same `\pos` row — but TTML has no fade and players hard-switch
  cues, so both lines rendered opaque on top of each other for the whole
  overlap window. Positioned cues are now time-deoverlapped per (style, y,
  alignment) row: an earlier cue's end is trimmed to the next later start.
  Glyphs within one line share identical start times and are never
  trimmed; alignment-band cues still stack via normal block flow.
- **TTML pos regions anchored at the wrong corner**: explicit positions
  (ASS `\pos`/`\move`) were emitted as `tts:origin` with no `tts:extent`,
  but TTML's origin is always the region's top-left corner while the model's
  (x, y) is an anchor — center/right anchored cues rendered shifted
  right-and-down (e.g. a top-center cue landed in the middle-right
  quadrant). Pos regions are now sized so the anchor falls on their
  edge/center (left/top: region starts at the point; right/bottom: region
  ends at it; center: region symmetric about the point, clamped to the
  frame), and the parser inverts this mapping from origin+extent+alignment,
  so write → parse round-trips the anchor exactly.
- **TTML writer emitted invalid `xml:id` for style names with spaces**: an
  ASS style like `OP - Eng` was used verbatim as `xml:id`, which is not a
  valid NCName — spec-compliant parsers read `style="OP - Eng"` as three
  style references (`OP`, `-`, `Eng`), collapsing distinct styles into one
  on round-trip. Style names are now sanitized to valid NCNames.
- **TTML unstyled text lost on regeneration**: the parser only recorded
  `<span>` content into `text_parts`, so mixed-content cues like
  `<p><span>red</span> plain <span>bold</span></p>` regenerated as
  `redbold`. All text segments (and `<br>`) are now recorded, so
  `text_parts` always concatenates back to the full cue text.
- **TTML/DFXP parser dropped all XML entities**: quick-xml emits `&amp;`,
  `&lt;`, `&gt;`, `&quot;`, `&apos;` and numeric character references as
  separate `GeneralRef` events, which the parse loop ignored — so
  `A &amp; B` parsed as `A  B`, corrupting any round-trip containing
  `& < > " '`. They are now resolved (unknown entities kept literal).
- **ASS override tags leaked into converted formats**: the ASS parser now
  parses `{...}` override blocks into `Subtitle::text_parts` (bold, italic,
  underline, `\c`/`\1c` primary color normalized to `#RRGGBB`, `\r` reset),
  strips tags with no text representation (`\pos`, `\an`, `\fad`, `\alpha`,
  `\t(...)` transforms, shadows, borders, `\fscx`/`\fscy`, …), and treats
  `\p1+` drawing-mode cues as having no visible text. `Subtitle::text`
  stays raw for ASS round-tripping. Previously every cue's raw override
  syntax (including vector drawing commands) was emitted verbatim when
  converting ASS to TTML and other formats.
- **ASS style lines with float values silently dropped**: the `Style:` regex
  required integers for ScaleX/ScaleY/Spacing/Angle/Outline/Shadow, but the
  ASS spec allows floats (`Outline: 3.6`). Such styles were skipped
  entirely, leaving every cue that referenced them without `style_props`
  (so e.g. ASS → TTML conversion lost all styling).
- **TTML `write_stream` bypassed the styling/position pipeline**: it
  hand-emitted bare `<p>` elements without the output filtering,
  `<styling>`/`<layout>` emission, dedup, or crossfade de-overlap that
  `to_string` runs — dropping `style_props`/`position` and emitting empty
  `<p></p>` for drawing cues. Both entry points now serialize through the
  same pipeline and produce byte-identical documents (regression-tested).
- **TTML region ids could collide with style ids**: a subtitle styled
  `r_top` (or `pos1`) landing in the top band emitted two elements with
  the same `xml:id` — invalid XML. Region ids are now minted against the
  document's style ids; the internal region id yields (`r_top_2`).
- **ASS `[Fonts]` block truncated by bracket-shaped data lines**: inside
  the `[Fonts]` section the parser treated any line shaped like
  `[...]` as a section header, but the uuencode alphabet includes `[`
  and `]` (data `[232, 0, 60]` encodes to exactly `[!!]`), so a real
  font payload could end the block early and mis-parse the rest of the
  file. Section switching inside `[Fonts]` now uses the known-header
  whitelist that libass uses (verified against `libaegisub` and
  `libass` sources); unknown `[...]` lines are font data.
- **VTT cue text escaping**: `vtt::to_string`/`write_stream` escape `&`,
  `<`, `>` as `&amp;`/`&lt;`/`&gt;`, and the parser unescapes them.
  Previously a literal cue text like `<u>一` reparsed as `一` (found by
  proptest). Note: SRT has the same latent issue but no standard entity
  escaping, so it is intentionally left as-is.

## [2.8.0] - 2026-09-24

### Added

- **Shot-change rules** (`shotlist` module + `SubtitleFormat::apply_shot_
  changes` + `PipelineOp::ApplyShotChanges`): parse a CMX3600 EDL shot
  list and trim cues so they end at least N frames before each cut and
  start at least M frames after (Netflix-style; a cue spanning a cut
  keeps its larger side; cues fully inside a guard zone are left
  untouched). CLI: `subtitler edit --shot-changes cuts.edl --fps 25
  [--before-frames 2] [--after-frames 12]`.

## [2.7.1] - 2026-09-18

### Fixed

- **Dependency vulnerabilities in release binaries** (4 dependabot alerts:
  3 moderate, 1 low): `cargo update` refresh of 82 lockfile packages, all
  SemVer-compatible. Security-relevant: `chacha20 0.10.2` (0.10.1 was
  yanked), `rustls 0.23.45`, `rustls-webpki 0.103.15`, `quinn-proto
  0.11.18`, `aws-lc-rs 1.18.1`, `aws-lc-sys 0.45.0`, `reqwest 0.13.5`,
  `hyper 1.11.1`, `tokio 1.53.1`. crates.io users were never affected
  (downstream lockfiles resolve independently); the fix matters for the
  prebuilt CLI binaries on the GitHub Release.
- **MSRV regression in the update**: `yoke-derive 0.8.3` uses
  `str::from_utf8` as an inherent associated function without declaring
  the raised rust_version, breaking `cargo +1.85 build`; pinned back to
  0.8.2 (see commit 6830ccb).

## [2.7.0] - 2026-09-17

### Added

- **Broadcaster guideline presets** (`guidelines` module): Netflix / BBC /
  TED / ARD-ORF-SRF-ZDF / Channel 4 rule sets verified against each
  broadcaster's published style guide. `SubtitleFormat::validate_guideline()`
  composes structural timing checks with the preset (per-line length, line
  count, duration bounds, minimum gap, reading speed). CLI:
  `subtitler validate --guideline netflix|bbc|ted|ard|channel4`.
- **4 new `ValidationIssue` variants**: `TooShortDuration`,
  `TooLongDuration`, `TooShortGap`, `LineCountExceeded`.
- **`SubtitleFormat::enforce_min_gap(min_gap_ms)`** (+ `PipelineOp::EnforceMinGap`):
  guarantee a minimum gap between cues by pulling back the earlier cue's end;
  start times stay fixed, impossible pairs are left for validation to report.
- **`SubtitleFormat::remove_repeating_lines()`** (+ `PipelineOp::RemoveRepeatingLines`):
  roll-up caption repair — collapse adjacent identical-text cues into one
  cue spanning the run.
- **`SubtitleFormat::merge_identical(max_gap_ms)`** (+ `PipelineOp::MergeIdentical`):
  merge identical-text cues within a gap threshold (overlapping duplicates
  always merge; a chorus repeated much later is preserved).
- **21-language character filter** (`normalize::Language` +
  `remove_other_language_chars`): strips letters that do not occur in the
  kept language(s) — Netflix/BBC-style editingtools.io language list plus
  Chinese. Only alphabetic characters are filtered; digits, punctuation,
  symbols and emoji survive. CLI: `normalize --filter-language <lang>
  [--second-language <lang>]`.
- **normalize cleanup extensions**: `fix_opening_hyphen_spacing`
  (`-Hello` → `- Hello`), `normalize_all_caps` (ALL-CAPS cues → sentence
  case, experimental), `remove_text_between(open, close)` (inclusive,
  non-greedy span removal). CLI flags `--fix-hyphens`, `--fix-caps`,
  `--remove-between OPEN CLOSE`, plus exposure of the v2.4.0 library-only
  helpers as `--merge-short-lines`, `--remove-linebreaks`,
  `--linebreaks-to-pipe`.
- **`model::convert::Timebase`** — SMPTE 12M timecode timebases
  (`Ndf(fps)`, `Df2997`, `Df5994`) with display ↔ wall-clock conversions
  (values verified against the Python model in AGENTS §6.4).
  `SubtitleFormat::reinterpret_framerate(from, to)` repairs drop-frame
  files misparsed as non-drop and vice versa (600601 → 600000 ms at the
  10-minute mark);
  `SubtitleFormat::snap_to_frames(fps)` rounds timestamps to whole frames.
  Both plus `SubtitleFormat::convert_rollup` (accumulated roll-up cues →
  progressive cues) are PipelineOps and `edit` CLI flags
  (`--reinterpret-timebase FROM TO`, `--snap-to-frames FPS`,
  `--convert-rollup`).
- **iTT (iTunes Timed Text) format** (+1 → 16 formats, feature `itt`):
  Apple's IMSC1 delivery profile. Parsing delegates to the TTML module;
  detection matches the IMSC1 profile designator and runs before the TTML
  detector (iTT files carry the shared TTML namespace). `to_string` emits
  base TTML — strict Apple delivery validation is future work.
- **Spruce STL format** (+1 → 17 formats, feature `spruce`): the
  text-based DVD Maestro / Spruce Technologies format. `$`-directives and
  `//` comments are skipped; data lines are `HH:MM:SS:FF,HH:MM:SS:FF,
  text` at the file's frame rate (`DEFAULT_FPS` = 25, override in the
  library API); `|` marks line breaks. Content-signature detection
  requires a data line plus a directive/comment; `.stl` stays mapped to
  EBU STL in `--from`/`--to` (force with `--from spruce`).
- CLI `about` text corrected: 13 → 15 formats (now 17 with iTT + Spruce STL).

### Changed

- **`normalize::filter_language` no longer strips punctuation.** It is now
  a thin wrapper over `remove_other_language_chars` (letters only are
  filtered); the v2.4.0 implementation also dropped non-ASCII punctuation
  and symbols. Its supported codes (`en`/`zh`/`ja`/`ko`/`ar`/`he`) are
  unchanged; the European language set is available via `Language` directly.

### Fixed

- **Flaky SRT/VTT round-trip proptests**: the `arb_subtitle` text strategy's
  comment claimed to exclude `& < >`, but the character class `\x20-\x7E`
  never actually did. When the RNG generated tag-bearing text, SRT/VTT parse
  normalized the tags into `text_parts` and the exact-text assertion failed
  (reproduced with minimal input `"<i>!"` after several green runs). The
  class now genuinely excludes those three bytes; tag round-trip through
  text_parts rendering remains future work.

## [2.6.1] - 2026-07-18

### Fixed

- **MSRV 1.85**: 4 more `let`-chain usages in `ass.rs`, `vtt.rs`, `microdvd.rs`
  refactored to nested `if let`. These were missed in v2.6.0.

## [2.6.0] - 2026-07-18

### Changed

- **Error type unification**: all 15 format modules now consistently return
  `AnyResult<SubtitleFile>` from `parse_content` (previously 7 modules returned
  `Result<_, SubtitleError>`, inconsistent with the v2.0 design intent of
  "internals use SubtitleError, public API uses AnyResult"). Enables uniform
  `?` usage across formats.
- **Magic number extraction**: time conversion constants (`MS_PER_HOUR`,
  `MS_PER_MINUTE`, `MS_PER_SECOND`, `DEFAULT_TAIL_MS`) extracted to
  `model::convert` and used throughout `utils.rs`, `ass.rs`, `subviewer.rs`,
  `scc.rs`, and `main.rs`.

### Fixed

- **MSRV 1.85 compatibility**: refactored 3 `let`-chain (`&& let`) usages in
  `srt.rs` to nested `if let`. Let-chains require Rust 1.86+ but MSRV is 1.85.
- **`api_surface.rs` feature gates**: every format reference now has
  `#[cfg(feature)]` so `cargo test --no-default-features --features srt --lib`
  passes.
- **CI clippy-matrix**: minimal builds (`--no-default-features`) now run
  `cargo clippy --lib` instead of `--all-targets`, because examples and
  integration tests reference multi-format modules.

## [2.4.1] - 2026-07-18

### Fixed

- **SCC text decode was completely broken (P1)**: `decode_scc_hex` parsed 4-digit
  hex tokens as u16 and checked the full range against ASCII, but SCC hex tokens
  are 2-byte pairs (e.g. `5468` = bytes `0x54='T'` + `0x68='h'`). All SCC text
  was silently lost since v2.0. Rewritten to split tokens into individual bytes
  with `& 0x7F` parity-bit masking.
- **DFXP detected as TTML**: two issues — TTML's detector wrongly claimed DFXP
  namespace `http://www.w3.org/2006/10/ttaf1` as its own; DFXP now matches both
  the 2006/04 and 2006/10 namespace variants. Detect-chain order swapped so DFXP
  is checked before TTML (both share the `<tt>` root element).
- **SubViewer auto-detection failed**: the bracket-header regex was a narrow
  whitelist that didn't include `[PRG]`, `[CD TRACK]`, etc. Unknown bracket
  lines caused the detector to break before reaching timestamps. Changed to
  match any `^\[...\]` bracket-header line.
- **SBV two-line format**: real YouTube SBV uses timestamps on one line, text on
  the next — subtitler only supported the comma-separated-on-one-line variant.
  Parser now handles both formats.
- **iTT SMPTE frame timecodes**: iTunes Timed Text uses `timeBase="smpte"` with
  `HH:MM:SS:FF` frame-format timecodes. `ttml_to_ms` now detects 3-colon SMPTE
  format and converts at 29.97fps.
- **MPL2 false positive on .txt files**: removed `.txt` extension mapping from
  MPL2 in `cli.rs` (too generic; Avid DS SubCap `.txt` files were misdetected).
- **Silent empty parse**: `subtitler parse` now emits a warning with actionable
  advice when parsing returns 0 subtitles.
- **Minimal build fix**: added missing `#[cfg(feature)]` gates on `cli.rs`
  `From<&model::Format>` impl for Dfxp/Whisper variants.

### Changed

- **344 tests** (up from 340 in v2.4.0).

## [2.4.0] - 2026-07-18

### Added

- **DFXP format** (`.dfxp`): W3C Distribution Format Exchange Profile, the
  predecessor to TTML. Same XML structure, different namespace. Delegates
  nearly all logic to the existing TTML module (~90% code reuse).
  Feature flag `dfxp`.
- **Whisper JSON format**: OpenAI Whisper speech recognition transcript
  format (`{"text", "segments":[{"start","end","text",...}]}`).
  Parses f64 seconds → u64 ms, serializes back to standard Whisper JSON.
  Feature flag `whisper`.
- **`RemoveDuplicates` PipelineOp**: removes consecutive subtitles with
  identical text (trimmed comparison), keeping the first occurrence's
  timing. `SubtitleBuilder::remove_duplicates()` + Pipeline + CLI `--dedup`
  support. JSON serializable (`"op":"RemoveDuplicates"`).
- **4 text normalization functions** in `subtitler::normalize`:
  `filter_language(text, lang)` — keeps only chars from a Unicode block
  (en/zh/ja/ko/ar/he); `merge_short_lines(text, max_chars)` — removes
  newlines from short lines; `remove_all_newlines(text)` — `\n` → space;
  `replace_newlines(text, sep)` — `\n` → custom separator.

## [2.3.0] - 2026-07-18

### Added

- **WASM tests**: 6 inline `#[wasm_bindgen_test]` functions covering all browser
  API entry points (parse_subtitles, convert_format, validate_subtitles, detect,
  get_info, normalize_text). Library compiles and tests for `wasm32-unknown-unknown`.
- **WASM CI job**: `cargo build --lib --target wasm32-unknown-unknown` on every
  push (full `wasm-pack test --node` deferred until binary/examples are gated).
- **MSRV CI job**: build + test on Rust 1.85 (`Cargo.toml` rust-version).
- **Clippy feature matrix**: now runs across default, `--no-default-features
  --features srt`, and `--features ttml` to catch `#[cfg]`-gated issues.
- **Cross-format conversion matrix** (23 pairs): every format has identity
  round-trip + at least 1 cross-format conversion verified (parse → serialize
  → reparse).
- **Chardetng fallback tests**: Shift_JIS and GBK fixtures for
  `encoding::decode_to_string`.
- **Proptest expansion**: `arb_subtitle` generator expanded to Unicode CJK;
  idempotency properties for sort, shift, and merge_adjacent; ASS round-trip.
- **Error-path tests**: graceful-degradation tests for malformed XML (TTML)
  and non-numeric frames (MPL2/MicroDVD).
- **Compile-time API surface test** (`tests/api_surface.rs`): verifies every
  format module exposes parse_content, parse_bytes, parse_stream, to_string,
  detect_format, generate, and write_stream (v2.2).

### Changed

- `wasm32` target: `criterion` and `proptest` dev-dependencies gated to
  non-wasm32 targets to enable library compilation on `wasm32-unknown-unknown`.
- All integration test files gated with `#![cfg(not(target_arch = "wasm32"))]`.

## [2.2.0] - 2026-07-18

### Added

- **`generate(subs, path, policy)` for all 13 formats** — previously only
  SRT and VTT had this file-write helper. ASS, SSA, MicroDVD, SubViewer,
  TTML, SBV, LRC, SAMI, MPL2, SCC, EBU STL now expose the same signature
  with format-appropriate defaults. For format-specific options (fps,
  drop_frame, header), call `to_string` directly and write with
  `tokio::fs::write`.
- **`parse_stream(content)` factory for 7 more formats** — MicroDVD,
  SubViewer, SBV, LRC, SAMI, MPL2, SCC now expose a public `parse_stream`
  constructor matching the SRT/VTT pattern (previously users had to call
  `XxxStream::new` directly).
- **`write_stream` for SAMI, MPL2, SCC** — these three had `StreamingParser`
  reads but no streaming write; now symmetric.
- **TTML `write_stream_async`** — async alternative to the deprecated
  sync `write_stream`. Bridges quick-xml's sync Writer via an in-memory
  buffer.
- **TTML header preservation** — `to_string(subs, header)` now writes the
  header into a `<head>` block instead of silently dropping it. Parameter
  renamed `_header` → `header`.
- **Shared `io` module** (`src/io.rs`) — `open_with_policy` and
  `write_with_policy` centralize the `WritePolicy` → file-open mapping.
  SRT/VTT `generate` now use these helpers.

### Deprecated

- `ttml::write_stream` (sync) — replaced by `write_stream_async`.
  Scheduled removal in 3.0.

### Changed

- **Compile-time API surface test** (`tests/api_surface.rs`) — verifies
  every format module exposes `parse_content`, `parse_bytes`, `parse_stream`,
  `to_string`, and `detect_format`. Future formats must pass this gate.

### See also

- `MIGRATION.md` "2.1 → 2.2" section: TTML `write_stream` deprecation.

## [2.1.0] - 2026-07-18

### Fixed

- **SCC drop-frame timecode correctness**: implement standard SMPTE 12M-1-2014
  drop-frame algorithm. Previously NTSC long-form SCC files (`;` separator)
  drifted ~3.6 seconds per hour because non-drop and drop-frame timecodes
  used the same formula. Also fixed `fps as u64` truncating 29.97 → 29.
  Numerical invariant: `01:00:00;00` (drop) now equals exactly 3600000ms.
- **EBU STL round-trip**: `ebu_stl::to_string` previously wrote corrupted TTI
  timecodes (`ms / 40` instead of milliseconds). Now round-trips correctly
  through `parse_bytes` (tolerance 80ms = 2 PAL frames).
- **UTF-16 BOM handling**: `encoding::decode_to_string` UTF-16BE/LE branches
  now strip the U+FEFF BOM (matching the UTF-8 path), skip the 2-byte BOM
  before decoding, and return empty string for inputs under 2 bytes.
- **CLI binary-format dispatch**: `subtitler parse`/`convert` no longer run
  text decoding on EBU STL binary input (previously raised InvalidEncoding
  or silently produced garbage via chardetng).
- **`split_long` zero-duration**: `chunk_duration` now forced `>= 1ms` with
  effective-end stretching, avoiding `start == end` subtitles when splitting
  very short subtitles (e.g. 3ms split into 8 chunks).

### Changed

- **Internal hardening**: `main.rs::cmd_info` `durations.iter().min().unwrap()`
  switched to `.copied().unwrap_or(0)` for local safety.
- **SCC streaming parser** now extracts the timecode separator from regex
  captures and threads `drop_frame` through `scc_timecode_to_ms` (previously
  the streaming path ignored drop-frame entirely).

### Dependencies

- `cargo update` for security: aws-lc-rs 1.17.1 → 1.17.3, aws-lc-sys
  0.42.0 → 0.43.0, cfg_aliases 0.2.1 → 0.2.2, tokio 1.52.3 → 1.53.0
  (all within existing Cargo.toml ranges, SemVer-compatible).

### See also

- `MIGRATION.md` "2.0 → 2.1" section: behavior changes for SCC drop-frame,
  EBU STL serialization, and UTF-16 decoding may require consumer action.

## [2.0.1] - 2026-07-18

### Fixed

- `cargo clippy --all-targets -- -D warnings` no longer fails:
  - `src/lrc.rs:268` `clippy::needless_borrow` removed.
  - `tests/pipeline_integration.rs` cleaned up (unused `PipelineOp`
    import, `len() >= 1` → `!is_empty()`, manual range containment →
    `(1000..=5000).contains(&)`). These were masked behind the lrc.rs
    failure during the 2.0.0 release.
- `Cargo.toml` description now correctly states "13 formats" (was
  "12 format families", contradicting the 13 features in `[features]`
  default and the README).

### Changed

- README, SKILL.md, AGENTS.md updated to match the v2.0 API (see below).


## [2.0.0] - 2026-07-17

### Breaking Changes

- All format modules (`srt`, `vtt`, `ass`, `ttml`, `sbv`, `lrc`, `sami`,
  `microdvd`, `subviewer`, `mpl2`, `scc`, `ebu_stl`) now consistently return
  `SubtitleFile` from `parse_content` / `parse_bytes` / `parse_file` / `parse_url`.
  Previously some modules returned `Vec<Subtitle>`.
- `utils::parse_timestamp` and `utils::parse_timestamps` now require a `Format`
  parameter for format-specific error messages.
- `encoding::decode_to_string` returns `Result<_, SubtitleError>` instead of
  `anyhow::Result`.
- `LrcData::to_string`, `SamiData::to_string`, `Mpl2Data::to_string`,
  `SccData::to_string` renamed to `render()` (avoid shadowing `std::ToString`).
- `SCC::to_string` now accepts `drop_frame: bool` parameter.

### Added

- Structured `SubtitleError` enum (11 variants) replacing `anyhow!()` macros
  in all format internals. Format-aware error messages with `format` context.
- `SubtitleFile` now derives `Deserialize` / `Serialize` for all variants.
- `LrcData` strong type with `LrcLine` structs preserving multi-timestamp fidelity.
- EBU STL `detect_format` strengthened: validates TTI block count matches
  header metadata in addition to size/structure checks.
- **Streaming parsers**: SRT `parse_stream` and VTT `parse_stream` yield
  subtitles one at a time without allocating a full `Vec`. VttStream upgraded
  from raw `u8` phases to proper enum with header tracking.
- **`SubtitleBuilder`**: chainable builder API wrapping `SubtitleFile`.
  Methods: `sort()`, `shift()`, `merge_adjacent()`, `split_long()`,
  `transform_fps()`, `remove_overlaps()`, `enforce_min/max_duration()`,
  `auto_extend_cps()`, `map()`, `filter()`.
- **`Pipeline` DSL** (`subtitler::pipeline`): declarative transformation
  pipeline with JSON serialization support. `Pipeline::new().sort().shift(500)`
  `.apply(file)`; or deserialize from JSON config.
- **CLI `pipeline` command**: `subtitler pipeline input.srt output.vtt --config ops.json`
  supports 10 operation types via JSON config files.
- Throughput benchmarks: 10k-subtitle SRT/VTT/ASS parse + round-trip.
- **WASM compilation**: the library now compiles to `wasm32-unknown-unknown`.
  `tokio`/`reqwest` gated behind `cfg(not(target_arch = "wasm32"))`. New
  `src/wasm.rs` exposes 6 `wasm-bindgen` functions for browser use.
  Complete browser demo in `examples/wasm/`.

### Changed

- `model.rs` split into `model/` sub-modules: `format.rs`, `trait.rs`,
  `subtitle.rs`, `types.rs`, `convert.rs`, `builder.rs`, `streaming.rs`,
  `validation.rs`, `mod.rs`.
- `main.rs` format dispatch simplified: all arms delegate directly to
  `format::parse_content`, removing duplicate `SubtitleFile` construction.
- `split_text_chunks` optimized: avoids O(n²) intermediate `format!()`
  allocations by pre-allocating `String::with_capacity` and byte-counting.
- `cmd_edit` refactored to use `SubtitleBuilder` internally (was direct
  `SubtitleFormat` method calls).

### Performance

- **Zero-copy parsing**: SRT/VTT parsers work directly on `&str` slices;
  removed per-line `.to_string()` calls in both main and streaming paths.
- All 12 format modules pre-allocate `Vec::with_capacity` based on content
  size estimates; EBU STL uses exact TTI count from header.
- VTT `header_lines` changed from `Vec<String>` to `Vec<&str>` with deferred
  `.join("\n")`.

### Fixed

- SCC `to_string` no longer hardcodes `drop_frame: true`; inherited from
  parsed input for round-trip correctness.
- Removed EBU STL `tti_timecode_to_ms` no-op function (timecode values are
  already in milliseconds from `parse_smpte_timecode`).

### Performance

- Lifted per-call regex compilation to `LazyLock` in `strip_tags`,
  `plaintext`, VTT `extract_text_parts`, ASS `parse_ass_tags` /
  `ass_to_plaintext`, `fix_ocr_errors`, and `srt::detect_format`.
- Removed the redundant second pass of `extract_text_parts` over every
  subtitle in the SRT and VTT parsers; parts are now extracted once at
  finalization.
- Trimmed `tokio` features from `full` to `["fs", "io-util",
  "rt-multi-thread", "macros"]`.

### Fixed

- `SubtitleFile::validate()` no longer misses overlaps on unsorted input.
  The overlap scan now sorts an index view by `(start, end)` and compares
  adjacent pairs, reporting original indices. The previous early-`break`
  produced false negatives when subtitles were out of order (and a
  one-directional check produced false positives on some non-overlapping
  pairs).
- `Subtitle::chars_per_second()` now counts `plaintext()` characters
  (excluding markup) instead of raw `text`. Fixes over-counting for tagged
  subtitles; affects `validate_extended`, `auto_extend_for_cps`, and CLI
  `info` output.
- SRT and VTT `to_string` now emit 1-based positional cue indices instead of
  echoing stored (potentially stale) indices. Fixes non-sequential cue
  numbers after `merge_adjacent`, `split_long`, or `filter`.
- Updated `chardetng` calls to the 1.0 API (`EncodingDetector::new` /
  `guess`) and bumped the dependency to `^1.0.0` so the crate compiles
  against the locked dependency.

### Added (cont.)

- `error` module with a typed `SubtitleError` enum (opt-in; existing
  `AnyResult` signatures unchanged).
- `ass::parse_bytes`, `ass::parse_file` (async), and `ass::parse_url`
  (http-gated) entry points, bringing ASS to parity with SRT/VTT.
- `regex_hotspots` criterion benchmark group for regression tracking.

### Changed

- **Breaking (within 0.x):** `validate()` overlap detection,
  `chars_per_second` semantics, and SRT/VTT output indices are corrected as
  described under Fixed. Consumers relying on the prior (buggy) behavior
  should review.

## [1.4.0] - 2026-07-17

### Added

#### New Format Support
- **SCC format (.scc)**: Scenarist Closed Caption format
  - CEA-608 standard for broadcast closed captions
  - SMPTE timecode format (HH:MM:SS;FF or HH:MM:SS:FF)
  - Drop-frame and non-drop-frame timecode support
  - Default 29.97 fps (NTSC)
  - Hex-encoded caption data decoding
  - Streaming parser (SccStream)
  - Widely used in US broadcast television

- **EBU STL format (.stl)**: European Broadcasting Union Standard Transmission Format
  - Professional broadcast-grade binary format
  - GSI (General Subtitle Information) block: 1024-byte file header
  - TTI (Text and Timing Information) blocks: 128-byte subtitle entries
  - SMPTE timecode format (HH:MM:SS:FF)
  - Multi-language subtitle support
  - Rich metadata (program title, language, creator info, etc.)
  - Binary parsing with precise timing
  - Standard in European broadcast industry

#### Format Support Summary
- Format support expanded from 11 to 13 formats
- Total test count: 216 tests (124 unit + 92 integration)
- Support matrix:
  - Web: SRT, VTT, TTML, SAMI
  - Video editing: ASS, SSA
  - DVD: MicroDVD, SubViewer
  - Broadcast: SCC, EBU STL
  - YouTube: SBV
  - Karaoke: LRC
  - Eastern Europe: MPL2

## [1.3.0] - 2026-07-17

### Added

#### New Format Support
- **SAMI format (.smi)**: Microsoft-developed subtitle format
  - HTML-like syntax with `<Sync>` and `<P>` tags
  - Multi-language subtitle support
  - CSS styling extraction
  - Streaming parser (SamiStream)
  - Widely used in Asian markets (Korea, China)

- **MPL2 format (.mpl)**: Frame-based subtitle format
  - Frame-accurate timing with configurable fps
  - Default 23.976 fps support
  - Frame ↔ millisecond conversion utilities
  - Streaming parser (Mpl2Stream)
  - Popular in Eastern Europe

#### Examples
- `parse-sami-content.rs`: SAMI parsing demonstration
- `parse-mpl2-content.rs`: MPL2 parsing with frame conversion
- `create-sami-file.rs`: SAMI generation with multi-language support
- `create-mpl2-content.rs`: MPL2 generation with custom fps
- `example.smi`: Sample SAMI subtitle file
- `example.mpl`: Sample MPL2 subtitle file

### Changed
- Format support expanded from 9 to 11 formats
- Examples expanded from 19 to 23

## [1.2.0] - 2026-07-17

Performance optimizations and streaming write support.

### Added

#### Streaming Write Support
- **write_stream() methods**: Async streaming write for all 9 formats
  - SRT/VTT/ASS/SBV/LRC/MicroDVD/SubViewer: `write_stream<W: AsyncWrite>`
  - TTML: `write_stream<W: std::io::Write>` (sync, quick-xml limitation)
  - Memory-efficient processing of large subtitle files
  - No full-string allocation needed

### Changed

#### Memory Optimizations
- **TextPart bitflags optimization**: Replace 3 bool fields with single bitflags
  - Memory reduction: 3 bytes + padding → 1 byte
  - New `TextFormat` bitflags with BOLD/ITALIC/UNDERLINE flags
  - Add accessor methods: `bold()`, `italic()`, `underline()`
  - Add setter methods: `set_bold()`, `set_italic()`, `set_underline()`
  - Maintain backward compatibility through method-based access

### Dependencies
- Add `bitflags` 2.x with serde feature

## [1.1.0] - 2026-07-17

Performance optimizations, API improvements, and enhanced flexibility.

### Added

#### API Enhancements
- **SubtitleFileBuilder**: Fluent API for constructing SubtitleFile with chainable methods
  - Support for all 9 formats
  - Auto-defaults for optional fields
  - Type-safe construction
- **ParseConfig**: Customizable parsing behavior with 5 configuration options
  - `preserve_indices`: Keep original cue numbers
  - `lenient_mode`: Tolerate format errors
  - `auto_detect_encoding`: Auto-detect text encoding
  - `max_duration_ms`: Maximum subtitle duration
  - `min_duration_ms`: Minimum subtitle duration
- **StreamingParser trait**: Unified interface for incremental parsing
  - `collect_all()`: Parse all remaining subtitles
  - `count_remaining()`: Count without collecting
  - Implemented for all 6 streaming parsers

### Changed

#### Performance Optimizations
- **SmallVec optimization**: Replaced `Vec<TextPart>` with `SmallVec<[TextPart; 4]>`
  - Reduces heap allocations by ~80%
  - Improves cache locality
  - Expected ~10% performance improvement

### Fixed
- Fixed ASS/SSA comment line parsing (regex pattern recognition)
- Fixed TTML timestamp format (using standard '.' separator instead of ',')
- Fixed SBV streaming parser compilation error

## [1.0.0] - 2026-07-16

This release marks the first stable version with unified architecture, complete format support, and production-ready quality.

### Added

#### Core Features
- **9 subtitle formats**: SRT, WebVTT, ASS/SSA, MicroDVD, SubViewer, TTML/IMSC (`quick-xml` based), SBV (YouTube), LRC (Lyrics).
- `SubtitleFormat` trait consolidating editing methods (`shift_all`, `validate`, `validate_extended`, `merge_adjacent`, `split_long`, `sort`, `map`, `filter`, `remove_overlaps`, `enforce_min_duration`, `enforce_max_duration`, `auto_extend_for_cps`, `extract_range`, `transform_framerate`) with default implementations.
- Unified parse entry points: `subtitler::parse_bytes`, `parse_file`, `parse_url` with auto-format-detection.
- `ParseError` typed error (`UnknownFormat` / `Unsupported` / `Decode` / `Io` / `Http`).
- Per-format Cargo feature flags (`srt`, `vtt`, `ass`, `ssa`, `microdvd`, `subviewer`, `ttml`, `sbv`, `lrc`) for compile-size trimming.
- Encoding detection via `chardetng`.

#### Streaming Parsers (Iter 9)
- **Streaming iterators for large-file incremental parsing**:
  - `SrtStream` — SRT streaming parser
  - `VttStream` — WebVTT streaming parser
  - `SbVStream` — YouTube SBV streaming parser
  - `LrcStream` — LRC lyrics streaming parser
  - `MicroDvdStream` — MicroDVD streaming parser
  - `SubViewerStream` — SubViewer streaming parser
- `srt::parse_stream` for incremental SRT parsing without allocating a `Vec`.

#### Quality & Normalization
- `quality` module: `QualityReport` generator (JSON-serializable), `Translator` trait for machine translation, `DummyTranslator`.
- `normalize::optimize_line_breaks` — smart line splitting at natural boundaries for readability.
- Text normalization: whitespace, quotes, punctuation, OCR error fixing, hearing-impaired tag stripping.
- `normalize_subtitle`, `strip_tags`, `plaintext` helpers.

#### CLI
- Full-featured CLI with subcommands: `parse`, `convert`, `validate`, `edit`, `info`, `detect`, `quality`, `normalize`, `shift`.
- 19 example programs covering all major use cases.

#### Builder Methods
- `Subtitle::with_index`, `with_style`, `with_settings`, `with_layer` builder methods.
- `parse_url_with(url, &client)` for custom `reqwest::Client` configuration.

### Changed

#### Breaking Changes
- **[BREAKING]** `SubtitleFormat` enum renamed to `Format`.
- **[BREAKING]** `SubtitleFile` enum expanded to 9 variants. `MicroDvd` and `SubViewer` are now first-class variants (previously collapsed into `Srt`, losing fps/header). `Ass`/`Ssa` wrap `AssData`. Added `Ttml`, `Sbv`, `Lrc`.
- **[BREAKING]** `srt::parse_content`, `parse_bytes` and the `vtt::` equivalents are now sync (not `async`). `parse_file`/`parse_url` remain async.
- **[BREAKING]** Subtitle struct: removed `layer`, `margin_l`, `margin_r`, `margin_v`, `effect` fields (ASS-only, Iter 8). These fields are no longer tracked per-subtitle; ASS output uses 0 defaults.
- **[BREAKING]** `reqwest` now uses `default-features = false, features = ["rustls"]`.
- **[BREAKING]** `tokio` features trimmed: `["fs", "io-util", "rt", "macros"]`; all `#[tokio::main]` use `current_thread` flavor.

#### Improvements
- MicroDVD round-trip now preserves fps (emits `{1}{1}fps` header when non-default).
- SubViewer round-trip preserves the `[INFORMATION]` header block.
- `parse_url` generates its own client (was `reqwest::get`).
- `microdvd::parse_bytes` returns `SubtitleFile` (was `(f64, Vec<Subtitle>)`).
- SRT `parse_stream` returns `Err` on malformed timestamps (was silently skipping).
- SubViewer centiseconds: rejects >2-digit fractional parts.
- `optimize_line_breaks` rewritten from recursion to loop (stack-safe).
- `extract_text_parts` skips regex when no `<` character present.
- VTT NOTE blocks: correctly exit to `Cue` state after the block.
- VTT voice speaker name: extracts actual name (`<v Alice>` → `"Alice"`).
- TTML: `<br/>`, `dur`, `tts:fontStyle`/`fontWeight`, namespace-agnostic parsing.
- `chars_per_second` counts plaintext (was counting tags).
- `encoding_rs`-based true decoding for GBK, Shift_JIS, Big5 (was failing).

### Fixed

#### Format-Specific Fixes
- ASS `is_comment`: was reading wrong capture group (15→14).
- SubViewer: `00:00:01.500` incorrectly parsed as 5000ms (now validated).
- LRC: 5-second default duration instead of zero.
- SBV `detect_format`: tightened to prevent false positives on SRT content.
- VTT: header preserved through unified entry point.
- MicroDVD FPS round-trip: emit fps header when non-default.
- `microdvd::parse_bytes`: replaced `unreachable!()` with proper `Err`.
- `sbv::detect_format`: tightened to require `H:MM:SS.mmm` time format.
- `vtt::parse_bytes` / unified `parse_bytes_as`: preserves the WEBVTT header.
- VTT NOTE blocks: correctly skipped, subtitles after them no longer lost.
- VTT voice tags: speaker name now extracted (was hardcoded to `"v"`).
- TTML: namespace-prefixed tags (`tt:p`), `<br/>` line breaks, `dur` attribute, `tts:fontStyle`/`tts:fontWeight` span styling now parsed.
- LRC parser: 5s default display duration instead of zero.

#### General Fixes
- `RE_TIMESTAMP` regex bounded (`\d{1,}`→`\d{1,4}`) to prevent ReDoS.
- `main.rs`: tracing subscriber no longer panics on double-init.
- `optimize_line_breaks` line ordering (LIFO→FIFO queue).
- `detect_format` across all modules: now decodes GBK/Shift_JIS/Big5 (was limited to UTF-8).

### Performance

#### Streaming & Memory Efficiency
- **Streaming parsers** for SRT/VTT/SBV/LRC/MicroDVD/SubViewer — no full-file allocation needed.
- `SrtStream` — incremental SRT parsing without allocating a `Vec`.
- Quick skip in `extract_text_parts` when no tags present.

#### Optimization Techniques
- Byte-scanning timestamp parser (replaces regex on hot path).
- `LazyLock`-cached regexes (zero compile-time overhead).
- Manual byte-scanning timestamp parser (replaces regex on the hot path).

### Removed

- Implicit degradation of MicroDVD/SubViewer into the `Srt` variant.
- Example `utility-ops` (superseded by `edit-operations` + `validate-subtitle`).
- Subtitle fields: `layer`, `margin_l`, `margin_r`, `margin_v`, `effect` (ASS-only, Iter 8).

### See also

- `MIGRATION.md` for a 0.1 → 1.0 upgrade guide.
