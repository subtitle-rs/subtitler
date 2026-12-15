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
#[test]
fn unsorted_gaps_use_timeline_and_original_indices() {
  let f = SubtitleFile::Srt(vec![
    Subtitle::new(1050, 2000, "later"),
    Subtitle::new(0, 1000, "early"),
    Subtitle::new(2500, 3500, "last"),
  ]);
  let r = evaluate(
    &f,
    &Rules {
      shots: None,
      max_gap_ms: Some(600),
      ..rules()
    },
  )
  .unwrap();
  let gaps: Vec<_> = r
    .findings
    .iter()
    .filter(|e| e.rule.ends_with("_GAP"))
    .map(|e| (e.index, e.rule.as_str()))
    .collect();
  assert_eq!(gaps, vec![(0, "SHORT_GAP")]);
  assert!(r.findings.iter().any(|e| e.rule == "DECR_START"));
}
#[test]
fn shot_lookup_matches_guard_intersections() {
  let file = SubtitleFile::Srt(vec![
    Subtitle::new(1080, 1920, "a"),
    Subtitle::new(1920, 3100, "b"),
  ]);
  let mut config = rules();
  config.shots.as_mut().unwrap().cuts_ms = vec![4000, 3000, 1000, 2000, 2000, 0];
  let report = evaluate(&file, &config).unwrap();
  let cuts: Vec<_> = report
    .findings
    .iter()
    .filter(|e| e.rule == "SHOT_GUARD")
    .map(|e| (e.index, e.details["cut_ms"].as_u64().unwrap()))
    .collect();
  assert_eq!(cuts, vec![(1, 2000), (1, 3000)]);
}

#[test]
fn per_line_limit_is_identical_with_or_without_preset() {
  for guideline in [None, Some(subtitler::GuidelinePreset::Netflix.guideline())] {
    for (text, longest) in [("12345\n你好世界", None), ("abc\n你好世界12", Some(6))] {
      let file = SubtitleFile::Srt(vec![Subtitle::new(0, 2000, text)]);
      let config = Rules {
        guideline: guideline.clone(),
        max_chars: 5,
        shots: None,
        ..rules()
      };
      let report = evaluate(&file, &config).unwrap();
      assert_eq!(report.findings.len(), usize::from(longest.is_some()));
      if let Some(chars) = longest {
        let finding = &report.findings[0];
        assert_eq!(finding.rule, "LONG_TEXT");
        assert_eq!(finding.details["TextTooLong"]["chars"], chars);
      }
    }
  }
}
