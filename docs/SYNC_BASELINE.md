# Anchor sync baseline

Run `python3 tests/fixtures/sync/run.py` from the crate directory. The script
generates original fixtures, sends only the two cue lists to the Rust example,
then checks the returned starts against an independent correspondence table.
See [results](../tests/fixtures/sync/README.md) and [parameters and metrics](../tests/fixtures/sync/results.json).
The version field follows Cargo.toml. The first baseline uses 2.14.0 with unchanged
sync code. Regenerate results when bumping the package version.

For solvable cases, median and nearest-rank P95 measure absolute start error
in milliseconds across source cues, including those absent from the reference.
Drift is the change in signed residual per minute within each known segment.
Jump errors are signed differences from the true split location and offset
change. A missing or additional segment fails the case. The unrelated case
passes only if no alignment is returned and contributes no timing samples.
The failure rate counts failed cases divided by all six cases.

## Input scope

| Tool | Inputs | Comparison status |
|---|---|---|
| subtitler | Subtitle texts and timings on both sides | Synthetic cases only |
| [aligner 0.1.6](https://docs.rs/aligner/0.1.6/aligner/) | Two sequences of time intervals | No external run |
| [ffsubsync, upstream usage guide](https://github.com/smacke/ffsubsync/blob/master/docs/usage.rst) | Subtitle input with a timed subtitle or media reference | No external run |

These cases isolate timing transformations. They do not measure performance
on real dialogue, translations or audio. A timing-only aligner may reasonably
align unrelated text with identical timing patterns. The unrelated negative
control therefore applies only to the text matcher.
