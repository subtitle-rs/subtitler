# Reading a conversion report

Run a preview from the crate root. The following examples use stdin with an
explicit input format. The CLI renders and parses the target in memory.

```sh
printf '0:00:01.000,0:00:02.000,\nHello\n' |
  cargo run --quiet -- convert - --from sbv --to srt --dry-run --strict --json
```

This two-line SBV cue yields a complete report with an empty entries list.
In a native SBV block, extra lines after the first text line are kept as
possible continuations in best-effort mode. They produce `source_line`
findings with one-based line numbers and block strict writes. A blank line
ends the block. Unattached input lines are also flagged. SRT timing-line
coordinates produce one `position` loss per affected cue.
For a batch job, use the exit status to stop on strict refusal. Parse stdout
for the JSON report and keep stderr separate. Configuration, input and I/O
errors can also fail the command. They may leave no report. A preview does
not check destination permissions.

## What each field proves

| Field | Interpretation |
|---|---|
| `complete` | No inspected item remains unverified. Known losses may still be present. |
| `rejected` | Strict policy blocked this operation. Best-effort conversions can succeed with findings. |
| `entries` | Changes grouped by feature and outcome. Strict mode accepts `converted` entries. Check the unit before adding counts. Several exceptions may refer to the same cue. |
| `evidence.input_cues` | Cues in the parsed source, after any requested word grouping. |
| `evidence.output_cues` | Cues read from the target, or null when parsing failed. |
| `evidence.exact_text` | Matching decoded text for corresponding visible cues. This excludes document structure and styling. |
| `evidence.exact_timing` | Matching start and end in the millisecond model after requested edits. This excludes precision lost on input. |

ASS/SSA comments are omitted from SRT and counted as `comment` losses.
The input count includes them. Comparisons use the remaining dialogue and
examples retain their original event numbers. WebVTT ruby contributes its
base text to SRT. Annotations are reported as losses. Entity decoding and
ASS line breaks are marked `converted` when changing representation.

When output counts differ unexpectedly, both match counters stay zero. The report records
`cue_count` and avoids guessing which cue was dropped or split. An unedited
same-format copy counts all parsed cues as exact because the bytes are identical.

## Why matching times can still fail strict mode

```sh
printf '{"segments":[{"start":1.1254,"end":2,"text":"Hello"}]}' |
  cargo run --quiet -- convert - --from whisper --to srt --dry-run --strict --json
```

This example deliberately exits unsuccessfully. The Whisper parser rounds the
start to 1125 ms. The SRT writer preserves those 1125 ms, so the decoded cue
matches. The report also records `source_precision` at the projection stage.
That finding captures the original 0.4 ms that cannot be expressed in SRT.

## Current coverage

See [capabilities](CAPABILITIES.md) for the compiled formats. Conditional
checks accept a limited input subset. Alternate syntax can be rejected if a
writer cannot reconstruct the source from plain cues. Extra lines, grouped
LRC timestamps, custom headers and additional Whisper fields may require
manual review. Exact playback and visual rendering are outside these checks.

Reproduce the handwritten fixtures and CLI policy tests with
`cargo test --test conversion_evidence --test trusted`.
