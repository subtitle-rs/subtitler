#![cfg(feature = "srt")]
use subtitler::{Subtitle, SubtitleFile, qc::*};
fn rules() -> Rules {
  Rules {
    guideline: None,
    max_chars: 42,
    max_cps: 25.,
    min_gap_ms: 100,
    max_gap_ms: Some(5000),
    shots: Some(Shots {
      source: "test".into(),
      cuts_ms: vec![1000, 1000],
      fps: 25.,
      before_frames: 2,
      after_frames: 2,
    }),
  }
}
#[test]
fn guard_boundaries_and_stability() {
  for (end, count) in [(919, 0), (920, 0), (921, 1)] {
    let f = SubtitleFile::Srt(vec![
      Subtitle::new(0, end, "a"),
      Subtitle::new(1080, 2000, "b"),
    ]);
    let original = f.clone();
    let r = evaluate(&f, &rules()).unwrap();
    assert_eq!(r.findings.len(), count);
    if count > 0 {
      assert_eq!(r.findings[0].details["suggested_ms"][1], 920)
    }
    assert_eq!(
      serde_json::to_vec(&r).unwrap(),
      serde_json::to_vec(&evaluate(&f, &rules()).unwrap()).unwrap()
    );
    assert_eq!(f, original)
  }
}
#[test]
fn gap_threshold_and_overlap() {
  for (start, expected) in [
    (999, "OVERLAP"),
    (1099, "SHORT_GAP"),
    (1100, ""),
    (1101, ""),
  ] {
    let f = SubtitleFile::Srt(vec![
      Subtitle::new(0, 1000, "a"),
      Subtitle::new(start, 2000, "b"),
    ]);
    let r = evaluate(
      &f,
      &Rules {
        shots: None,
        ..rules()
      },
    )
    .unwrap();
    assert_eq!(
      r.findings
        .iter()
        .map(|e| e.rule.as_str())
        .collect::<String>(),
      expected
    )
  }
}
#[test]
fn empty_shot_list_fails() {
  let mut opts = rules();
  opts.shots.as_mut().unwrap().cuts_ms.clear();
  assert!(evaluate(&SubtitleFile::Srt(vec![]), &opts).is_err())
}
