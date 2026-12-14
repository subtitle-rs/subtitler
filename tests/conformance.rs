#![cfg(feature = "vtt")]

use serde::Deserialize;
use std::path::Path;
use subtitler::vtt;

#[derive(Deserialize)]
struct Manifest {
  webvtt: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
  name: String,
  input: String,
  #[serde(default)]
  expected_cues: Vec<ExpectedCue>,
}

#[derive(Deserialize)]
struct ExpectedCue {
  #[serde(default)]
  id: Option<String>,
  #[serde(default)]
  start: Option<u64>,
  #[serde(default)]
  end: Option<u64>,
  text: String,
}

#[test]
fn selected_wpt_webvtt_cases() {
  let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/conformance");
  let manifest_text = std::fs::read_to_string(root.join("manifest.json"))
    .expect("read tests/conformance/manifest.json");
  let manifest: Manifest =
    serde_json::from_str(&manifest_text).expect("valid tests/conformance/manifest.json");
  assert!(!manifest.webvtt.is_empty(), "manifest has no WebVTT cases");

  let mut cue_count = 0;
  for case in &manifest.webvtt {
    let input = std::fs::read_to_string(root.join(&case.input))
      .unwrap_or_else(|error| panic!("read fixture {}: {error}", case.input));
    let document = vtt::parse_document(&input)
      .unwrap_or_else(|error| panic!("parse fixture {}: {error}", case.name));
    assert_eq!(
      document.cues.len(),
      case.expected_cues.len(),
      "cue count for {}",
      case.name
    );

    for (index, (actual, expected)) in document.cues.iter().zip(&case.expected_cues).enumerate() {
      let label = format!("{} cue {index}", case.name);
      assert_eq!(actual.id, expected.id, "id: {label}");
      assert_eq!(actual.text, expected.text, "text: {label}");
      if let Some(start) = expected.start {
        assert_eq!(actual.start, start, "start: {label}");
      }
      if let Some(end) = expected.end {
        assert_eq!(actual.end, end, "end: {label}");
      }
    }
    cue_count += document.cues.len();
  }

  eprintln!(
    "conformance(webvtt): {} cases, {cue_count} cues, 0 skipped",
    manifest.webvtt.len()
  );
}
