# Migration Guide

## 2.14 → 2.15 (in development)

- The new `conversion` and `qc` modules are optional. Existing trait signatures
  and the default validation JSON shape remain unchanged.
- CLI conversion now writes EBU STL as bytes. Use `conversion::render_bytes`
  in Rust for binary output. The legacy string API cannot represent arbitrary
  bytes. CLI conversion shifts now update grouped LRC timestamps.
- With or without report flags, CLI conversion to SRT omits ASS/SSA comments,
  strips override and drawing commands, decodes WebVTT entities and keeps
  possible SBV continuation lines. WebVTT shifts retain interleaved notes.
  The existing Rust string API is unchanged.
- Any of `--dry-run`, `--report`, `--json` or `--strict` enables the audited path. Unedited
  same-format conversions return the original bytes after parsing. Custom
  `--fps` is unsupported in this path. SSA generation uses the ASS writer,
  which counts as an approximation.
- Report schema 1 adds `evidence`. The exact counts compare decoded cue text
  and requested millisecond timing independently. If cue counts differ unexpectedly, no
  ordinal comparisons are attempted. A null output count indicates that
  re-parsing failed. Unedited byte copies count all parsed cues as exact.
- Report schema 1 groups changes by feature, stage and result. Strict mode
  permits equivalent changes marked `converted`. Counts use
  the indicated unit. Examples are one-based source positions, capped at
  three per entry. Document-wide findings have no position. The complete
  flag describes audit coverage. Check entries for actual losses even when
  complete is true. Unknown source information produces `unverified`.
  Strict rejection returns `ConversionError::Rejected(report)`. Input errors
  are separate. Successful strict conversion covers the inspected model,
  without a guarantee of identical rendering across players.
- QC schema 1 includes effective rules and sorted findings. Explicit limits
  override presets. QC checks character limits per line even without a preset.
  Maximum gap defaults to 5000 ms without a preset and is
  otherwise opt-in. Shot checks default to 25 fps and two guard frames on
  each side. Supply the project rate for EDL input. Empty cut lists fail.
  Gap checks use chronological neighbors and return original cue indices.
  The original subtitle file remains unchanged.

## 2.13 → 2.14

### Breaking

- None. This release adds new document-level APIs; no existing enum variants
  or struct fields were added or removed.

### Additions (non-breaking)

- **WebVTT document API**: `vtt::VttDocument`, `VttBlock`, `VttCue`,
  `vtt::parse_document`, `vtt::to_string_document` preserve STYLE/REGION/NOTE
  blocks and arbitrary cue identifiers. `VttCue::text_tree()` exposes a
  structured cue-text tree (`VttCueText`, class/voice/lang/ruby nodes).
- **ASS/SSA document API**: `ass::AssDocument` and `AssSection` preserve all
  sections and source lines; use `section`/`section_mut` for raw edits and
  `to_subtitle_file()` for the legacy view.
- **TTML document API**: `ttml::TtmlDocument` preserves root attributes and
  head `<metadata>`; `language()`/`profile()` expose common metadata values.
- More IMSC 1.1 Text static checks in `validate --imsc`.
- `tests/conformance/` adds a small WPT-derived WebVTT fixture set and CI job.

### Behavior changes

- `itt::to_string` now writes the IMSC1 profile declaration; `dfxp::to_string`
  writes DFXP namespaces. Serialized iTT/DFXP round trips now detect as their
  original format instead of plain TTML.
- The legacy WebVTT parsers now skip `STYLE`/`REGION` blocks instead of
  treating them as cue text. A line like `-->` or `foo-->` that is not a
  valid timing line is treated as a cue identifier rather than a hard error;
  document-mode identifiers keep leading/trailing whitespace.
- `dfxp` and `itt` features now imply `ttml`, so enabling either alone builds
  the required parser/serializer.

## 2.12 → 2.13

### Breaking (enum additions)

- **`ValidationIssue` gains two variants**: `ImscMissingAttribute` and
  `ImscProhibited` (IMSC 1.1 profile checks). Exhaustive matches need
  the new arms.

### Additions (non-breaking)

- `imsc` module (`imsc_validate`) and `validate --imsc`.
- EBU-TT-D documents read/convert through the TTML path (detection and
  golden read tests).

## 2.11 → 2.12

### Breaking (struct additions)

- **`TextPart` gains `karaoke: Option<KaraokeSpan>`** (ASS `\k`-family
  timing). Exhaustive struct literals/matches need the new field;
  `TextPart::new`/`TextPart::plain` set it to `None`, and serde
  defaults keep old documents loading.
- **`PipelineOp` gains four variants**: `AutoSync`, `Stretch`,
  `SnapToShotChanges`, `SplitOverlong` — exhaustive matches need arms
  (or a wildcard).

### Additions (non-breaking)

- `sync` module (`SyncOptions`/`SyncSegment`/`SyncReport`/
  `auto_sync_file`), `SubtitleFormat::auto_sync`, the
  `subtitler sync` CLI, `SubtitleFormat::stretch_timeline`/
  `snap_to_shot_changes`/`split_overlong`, and enhanced word-level LRC
  output for karaoke cues.

## 2.10 → 2.11

### Behavior change (minor)

- **SSA v4.00 files now parse fully and detect as `Format::Ssa`.**
  Previously SSA content detected as `Ass` and produced zero cues (the
  parsers assumed the ASS V4+ field order). Code matching on
  `Format::Ssa`/`Format::Ass` in detection results may see the new
  value when ssa is enabled; without the `ssa` feature SSA still
  detects as `Ass`.
- **`ssa` feature now implies `ass`.** Enabling `ssa` alone previously
  did not compile; enabling it now also enables the shared ass module.

### Additions (non-breaking)

- `normalize --fix-tags` (also in `--all`) and
  `normalize --translit-cyr`; library functions
  `normalize::fix_invalid_tags` / `normalize::transliterate_cyrillic`.
- CI: `wasm-test` job, weekly fuzz smoke, test/clippy matrices upgraded
  to `--all-targets` across feature combos.

## 2.9 → 2.10

### Additions (non-breaking)

- **`cli` feature** (on by default): the CLI binary and its `clap` /
  `tracing-subscriber` dependencies are now behind an opt-in feature.
  `cargo install subtitler` and default builds are unchanged; library
  consumers with `default-features = false` drop the CLI dependency tree
  (22 packages for a `srt,vtt`-only build) and can restore the binary
  with `features = ["...", "cli"]`.

### Behavior change (minor)

- **TTML `x-bg` background vocals get a separating space when
  flattened.** Parsing an Apple Music-style TTML whose
  `<span ttm:role="x-bg">` is glued to the main vocal with no whitespace
  now inserts one space in `Subtitle::text`/`text_parts` (previously the
  two voices concatenated: `Ahahahaha(Oh, you like that?)` →
  `Ahahahaha (Oh, you like that?)`). Conversions to LRC/SRT/plain text
  are affected accordingly. Code that relies on the glued form must
  strip the space itself; round trips through TTML stay stable.

## 2.8 → 2.9

### Breaking: `ass::to_string` / `ass::write_stream` gain a `fonts` parameter

Embedded-font support (the ASS/SSA `[Fonts]` section) was added. Both
serializers now take the font list to emit:

```rust
// Before
ass::to_string(&info, &styles, &subs);
ass::write_stream(&info, &styles, &subs, &mut writer).await?;

// After
ass::to_string(&info, &styles, &subs, &[]);
ass::write_stream(&info, &styles, &subs, &[], &mut writer).await?;
```

- Pass `&[]` if you don't use embedded fonts.
- Round-trip: `ass::parse_*` populates `AssData.fonts`; pass
  `&data.fonts` to preserve them on output (empty fonts emit no
  `[Fonts]` section, matching pre-2.9 output).

### Breaking: new public struct fields

`Subtitle` gains `style_props: Option<StyleProps>` and `AssData` gains
`fonts: Vec<AssFont>`. Code that constructs these structs with exhaustive
struct literals or matches them exhaustively no longer compiles:

```rust
// Before
Subtitle { start, end, text, .. };

// After
Subtitle { start, end, text, style_props: None, .. };
```

Fields are `Option`/`Vec` and default to `None`/empty; parsers set them
automatically.

## 2.7.x → 2.8.0

### Additions only (non-breaking)

- **Shot-change rules**: `shotlist::parse_edl_cuts` (CMX3600 EDL → cut
  points), `SubtitleFormat::apply_shot_changes(cuts, before_frames,
  after_frames, fps)` (Netflix-style guard frames; trim semantics, text
  untouched), `PipelineOp::ApplyShotChanges`, and
  `subtitler edit --shot-changes <edl> --fps 25 [--before-frames]
  [--after-frames]`.
- Nothing else changed; no migration steps required.

## 2.6.x → 2.7.0

### Behavior change (minor breaking)

- **`normalize::filter_language` no longer strips punctuation.** It is now
  a thin wrapper over the new `remove_other_language_chars`, which filters
  only *alphabetic* characters; the v2.4.0 implementation also dropped
  non-ASCII punctuation and symbols (e.g. CJK `，`, `…`, emoji) even when
  they belonged to the kept language. Code that relied on punctuation
  being removed should post-process with a punctuation sweep. The
  supported codes (`en`/`zh`/`ja`/`ko`/`ar`/`he`) are unchanged.

### Additions (non-breaking)

- **Two new formats**: iTT (`.itt`, feature `itt`) and Spruce STL
  (feature `spruce`). Format count: v2.6: 15 → v2.7: **17**.
- **`guidelines` module**: broadcaster QC presets (Netflix / BBC / TED /
  ARD-ORF-SRF-ZDF / Channel4) with `SubtitleFormat::validate_guideline`
  and CLI `validate --guideline <preset>`. Four new `ValidationIssue`
  variants: `TooShortDuration`, `TooLongDuration`, `TooShortGap`,
  `LineCountExceeded` (non-exhaustive matches on this enum need arms).
- **Timing APIs**: `model::convert::Timebase` (NDF/DropFrame timebases),
  `reinterpret_framerate`, `snap_to_frames`, `enforce_min_gap`.
- **Dedup / cleanup APIs**: `remove_repeating_lines`, `merge_identical`,
  `remove_other_language_chars` (+ `Language` enum), `fix_opening_hyphen_spacing`,
  `normalize_all_caps`, `remove_text_between`, Whisper word-level merging
  (`merge_words`, `parse_content_as_words`).
- **New PipelineOps**: `EnforceMinGap`, `RemoveRepeatingLines`,
  `MergeIdentical`, `SnapToFrames`, `ReinterpretTimebase`, `ConvertRollup`
  (serde-tagged; exhaustive matches need new arms).
- **New CLI flags**: `validate --guideline`; `edit --snap-to-frames`,
  `--reinterpret-timebase`, `--convert-rollup`; `normalize
  --filter-language/--second-language/--merge-short-lines/
  --remove-linebreaks/--linebreaks-to-pipe/--fix-hyphens/--fix-caps/
  --remove-between`; `convert --from-words`.

### Migration steps

1. Exhaustive `match` on `ValidationIssue` or `PipelineOp`: add the new
   arms (or a wildcard).
2. If you used `filter_language` to strip punctuation, add an explicit
   punctuation-removal step.
3. Nothing else — all other additions are opt-in.

## 2.3 → 2.4

### Additions (non-breaking)

- **Two new formats**: DFXP (`.dfxp`) and Whisper JSON (feature flags
  `dfxp` and `whisper`, enabled by default).
- **`RemoveDuplicates` PipelineOp**: new op for deduplication.
- **4 normalize functions**: `filter_language`, `merge_short_lines`,
  `remove_all_newlines`, `replace_newlines`.

### Format count

- v2.3: 13 formats. v2.4: **15 formats** (+DFXP, +Whisper).

## 2.2 → 2.3

### No breaking changes

2.3 is a test/CI hardening release. No public API changes. All existing
2.2 code compiles and behaves identically.

### Developer-facing changes

- `criterion` and `proptest` are now gated to non-wasm32 targets; if your
  downstream project depends on these dev-dependencies for wasm32, add them
  explicitly.
- Integration test files now carry `#![cfg(not(target_arch = "wasm32"))]`;
  custom test runners for wasm32 must set up their own entrypoints.

## 2.1 → 2.2

### Additions (non-breaking)

- 11 more formats now expose `generate(subs, path, policy)`. Existing
  SRT/VTT users see no change.
- 7 more formats now expose `parse_stream(content)`.
- SAMI/MPL2/SCC now have `write_stream`.

### Deprecation

- `ttml::write_stream` (sync) is deprecated. Migrate to
  `ttml::write_stream_async`:
  ```rust
  // Before
  ttml::write_stream(&subs, &mut file)?;
  // After
  ttml::write_stream_async(&subs, &mut file).await?;
  ```
  The sync version remains until 3.0.

### Behavior change (TTML)

- `ttml::to_string(subs, header)` no longer ignores `header`. If you
  were passing `Some("...")` expecting it to be dropped, the output
  will now contain a `<head>` block.

## 2.0 → 2.1

### Behavior changes

- **SCC drop-frame timecodes**: previously SCC used the non-drop formula for
  all timecodes, causing NTSC long-form video (`;` separator) to drift ~3.6
  seconds per hour. 2.1 correctly implements SMPTE 12M-1-2014 drop-frame.
  If you relied on the (incorrect) numerical values, re-parse your SCC files.
  Key invariant: `01:00:00;00` (drop) now equals exactly 3600000ms (was
  ~3603604ms under the buggy non-drop handling).

- **EBU STL serialization**: previously `ebu_stl::to_string` wrote corrupted
  TTI timecodes (`ms / 40` instead of milliseconds). 2.1 produces correct
  files that round-trip through `parse_bytes`. Old corrupted files are not
  parseable by 2.1, but were unusable anyway.

- **UTF-16 decoding**: UTF-16-encoded subtitle files now correctly strip the
  U+FEFF BOM (matching UTF-8 path behavior). Downstream code that depended
  on a leading BOM character must be adjusted.

- **`split_long` duration**: when a subtitle's duration is shorter than the
  number of chunks it splits into, the effective end is now stretched so
  every chunk has at least 1ms duration. Subtitles that previously had
  `start == end` (zero-duration, failing `validate()`) are now valid.

### Additions

- `encoding::decode_to_string` now skips the 2-byte BOM before UTF-16 decoding
  and returns an empty string (not a panic/error) for inputs under 2 bytes.
- `scc_timecode_to_ms` now takes a `drop_frame: bool` 6th argument.

---

# Migrating from 1.x to 2.0.0

2.0.0 completes the v2 API unification — all `parse_*` functions now return
`SubtitleFile`, errors are structured, and the internals have been modularized.

## All `parse_content` / `parse_bytes` / `parse_file` return `SubtitleFile`

Every format module (SRT, VTT, ASS, TTML, SBV, LRC, SAMI, MicroDVD,
SubViewer, MPL2, SCC, EBU STL) now consistently returns `SubtitleFile`
from all public parse entry points. Previously some modules returned
`Vec<Subtitle>` (e.g. VTT, MPL2 parse_bytes).

```rust
// Before (1.x)
let subs: Vec<Subtitle> = subtitler::vtt::parse_content(&text)?;
let subs: Vec<Subtitle> = subtitler::mpl2::parse_bytes(data)?;

// After (2.0)
let file: SubtitleFile = subtitler::vtt::parse_content(&text)?;
let file: SubtitleFile = subtitler::mpl2::parse_bytes(data)?;
// Access subtitles via trait:
let subs: &[Subtitle] = file.subtitles();
```

## Accessing subtitles from `SubtitleFile`

`SubtitleFile` is a parsed file, not a `Vec`. Use the `SubtitleFormat`
trait to access shared methods:

```rust
use subtitler::SubtitleFormat; // re-exported from model

let file = subtitler::srt::parse_content(&content)?;
let count = file.subtitles().len();        // not file.len()
let first = &file.subtitles()[0];           // not &file[0]
file.validate();                           // trait method
file.sort();                               // trait method
```

## `parse_timestamp` / `parse_timestamps` now require `Format`

```rust
// Before
subtitler::utils::parse_timestamp("00:00:01,000")?;

// After
subtitler::utils::parse_timestamp("00:00:01,000", Format::Srt)?;
subtitler::utils::parse_timestamps("... --> ...", Format::Vtt)?;
```

## Structured errors: `SubtitleError` replaces `anyhow` in internals

Format modules now use structured `SubtitleError` variants instead of
`anyhow!()` macros. Public API still returns `AnyResult` via `?` coercion.

New error variants give you format-aware context:

```rust
match subtitler::srt::parse_content(&text) {
  Ok(file) => { /* ... */ }
  Err(e) => {
    // e is anyhow::Error, but the source is a SubtitleError:
    if let Some(se) = e.downcast_ref::<subtitler::error::SubtitleError>() {
      match se {
        SubtitleError::InvalidTimestamp { format, value } => { /* ... */ }
        SubtitleError::UnexpectedLine { format, row, expected, got } => { /* ... */ }
        _ => {}
      }
    }
  }
}
```

## `encoding::decode_to_string` returns `Result<_, SubtitleError>`

```rust
// Before
let text: anyhow::Result<String> = subtitler::encoding::decode_to_string(data);

// After
let text: Result<String, subtitler::error::SubtitleError> =
  subtitler::encoding::decode_to_string(data);
```

## `SCC::to_string` now accepts `drop_frame` parameter

```rust
// Before
let scc = subtitler::scc::to_string(&subs);

// After
let scc = subtitler::scc::to_string(&subs, true);  // drop-frame
let scc = subtitler::scc::to_string(&subs, false); // non-drop-frame
```

## Data type `to_string()` renamed to `render()`

`LrcData::to_string`, `SamiData::to_string`, `Mpl2Data::to_string`,
`SccData::to_string` renamed to `render()` to avoid shadowing
`std::string::ToString`.

```rust
// Before
data.to_string();

// After
data.render();
```

## Available feature flags

```toml
subtitler = { version = "2.0", default-features = false,
  features = ["srt", "vtt", "ass", "ssa", "microdvd", "subviewer",
              "ttml", "sbv", "lrc", "sami", "mpl2", "scc", "ebu_stl", "http"] }
```

---

# Migrating from 0.1.x to 1.0.0

1.0.0 unifies the subtitle architecture. Here's how to update.

## `SubtitleFormat` enum renamed to `Format`

```rust
// Before
use subtitler::model::SubtitleFormat;
let f: SubtitleFormat = file.format();

// After
use subtitler::model::Format;
let f: Format = file.format();
```

(`SubtitleFormat` is now the name of a **trait** — see below.)

## New `SubtitleFormat` trait

Methods like `validate()`, `shift_all()`, `merge_adjacent()`, `sort()`,
`map()`, `filter()` etc. moved from inherent methods on `SubtitleFile` to the
`SubtitleFormat` trait (with default implementations). Bring the trait into
scope at call sites:

```rust
use subtitler::model::SubtitleFormat; // or: use subtitler::SubtitleFormat;
file.validate();   // works
file.shift_all(1000);
```

## New `SubtitleFile` variants: `MicroDvd`, `SubViewer`, `Ssa`

MicroDVD and SubViewer no longer collapse into `Srt`. If you pattern-match on
`SubtitleFile`, add arms (and note they now preserve data that was previously
silently lost):

```rust
// Before: MicroDVD parsed as SubtitleFile::Srt(...), fps discarded.
// After:
match file {
  subtitler::model::SubtitleFile::MicroDvd { fps, subtitles } => { /* fps preserved */ }
  subtitler::model::SubtitleFile::SubViewer { header, subtitles } => { /* header preserved */ }
  subtitler::model::SubtitleFile::Ssa(data) => { /* shares AssData shape with Ass */ }
  _ => {}
}
```

## Parsing cores are now sync

`srt::parse_content`, `srt::parse_bytes`, and the `vtt::` equivalents are no
longer `async`:

```rust
// Before
let subs = subtitler::srt::parse_content(&text).await?;

// After
let subs = subtitler::srt::parse_content(&text)?;
```

`parse_file` and `parse_url` remain `async`.

## New unified entry points (recommended)

```rust
let file = subtitler::parse_bytes(&data)?;
let file = subtitler::parse_file("path.sub").await?;
#[cfg(feature = "http")]
let file = subtitler::parse_url("https://example.com/sub.vtt").await?;
```

## Removed Subtitle fields

The `Subtitle` struct no longer has `layer`, `margin_l`, `margin_r`, `margin_v`, or `effect` fields.

## Per-format feature flags

```toml
subtitler = { version = "1.0", default-features = false, features = ["srt", "vtt"] }
```

Available flags: `srt`, `vtt`, `ass`, `ssa`, `microdvd`, `subviewer`, `ttml`, `sbv`, `lrc`, `sami`, `mpl2`, `scc`, `ebu_stl`, `http`.
