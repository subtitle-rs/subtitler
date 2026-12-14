# v2.14 conformance fixtures

This directory holds the small, explicitly scoped fixture set used by
`tests/conformance.rs`.

## Current scope

- `webvtt`: two decoded input bodies from WPT
  `webvtt/parsing/file-parsing/support/ids.test` and
  `header-garbage.test`. Only cue id/text/time assertions are transcribed.
- The upstream source, license, retrieval date, and file revision are in
  `manifest.json`; the WPT license is in `WPT-LICENSE.md`.
- `arrows.test` is explicitly **not imported**: the current parser does not
  yet handle all WPT block-splitting/error-recovery cases. Only related
  identifier edge cases are covered by unit regressions.

## Run

```text
cargo test --test conformance -- --nocapture
```

The manifest is intentionally minimal and reviewable. Adding a fixture
requires its source, license, in-scope assertions, and any exclusion reason
to be recorded before it is used in CI.
