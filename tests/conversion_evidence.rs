//! Handwritten source fixtures, independent of the format writers.
#![cfg(feature = "srt")]
use subtitler::{Format, conversion::*};

fn strict() -> ConvertOptions {
  ConvertOptions {
    strict: true,
    ..Default::default()
  }
}

#[test]
fn plain_sources_and_unconsumed_lines() {
  let cases: &[(Format, &str, &str)] = &[
    #[cfg(feature = "microdvd")]
    (
      Format::MicroDvd,
      "{24}{48}Hello",
      "00:00:01,001 --> 00:00:02,002",
    ),
    #[cfg(feature = "mpl2")]
    (
      Format::Mpl2,
      "[24][48]Hello",
      "00:00:01,001 --> 00:00:02,002",
    ),
    #[cfg(feature = "spruce")]
    (
      Format::Spruce,
      "00:00:01:00,00:00:02:00,Hello",
      "00:00:01,000 --> 00:00:02,000",
    ),
    #[cfg(feature = "sbv")]
    (
      Format::Sbv,
      "0:00:01.000,0:00:02.000,Hello",
      "00:00:01,000 --> 00:00:02,000",
    ),
    #[cfg(feature = "sbv")]
    (
      Format::Sbv,
      "0:00:01.000,0:00:02.000\r\nHello",
      "00:00:01,000 --> 00:00:02,000",
    ),
    #[cfg(feature = "lrc")]
    (
      Format::Lrc,
      "[00:01.00]Hello",
      "00:00:01,000 --> 00:00:06,000",
    ),
  ];
  for &(from, input, timing) in cases {
    let out = convert_with_report(input.as_bytes(), from, Format::Srt, &strict()).unwrap();
    assert_eq!(
      String::from_utf8(out.output).unwrap().trim(),
      format!("1\n{timing}\nHello")
    );
    let dirty = format!("{input}\nignored content\n");
    let result = convert_with_report(dirty.as_bytes(), from, Format::Srt, &strict());
    assert!(result.is_err());
  }
}

#[cfg(all(feature = "ass", feature = "vtt"))]
#[test]
fn ass_and_vtt_to_srt_report_rich_feature_losses() {
  let ass = br#"[Script Info]
Title: Broadcast Master
ScriptType: v4.00+
PlayResX: 1920
PlayResY: 1080

[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding
Style: Top,Arial,48,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,-1,0,0,0,100,100,0,0,1,2,2,8,10,10,10,1

[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
Dialogue: 0,0:00:01.00,0:00:02.00,Top,,0,0,0,,{\pos(960,100)}Styled
"#;
  let out = convert_with_report(ass, Format::Ass, Format::Srt, &Default::default()).unwrap();
  for feature in [
    "script_info",
    "style_section",
    "position",
    "style",
    "font_family",
    "font_size",
    "bold",
  ] {
    assert!(
      out.report.entries.iter().any(|e| e.feature == feature),
      "missing {feature}: {:?}",
      out.report.entries
    );
  }
  let strict_result = convert_with_report(ass, Format::Ass, Format::Srt, &strict());
  assert!(matches!(strict_result, Err(ConversionError::Rejected(_))));

  let vtt = b"WEBVTT - source metadata\n\nSTYLE\n::cue { color: lime }\n\nREGION\nid: bottom\nwidth: 60%\n\ncue-id\n00:00:01.000 --> 00:00:02.000 line:10% position:20% align:start\n<c.loud>Hello</c>\n";
  let out = convert_with_report(vtt, Format::Vtt, Format::Srt, &Default::default()).unwrap();
  for feature in ["header", "style_block", "region", "identifier", "class"] {
    assert!(
      out.report.entries.iter().any(|e| e.feature == feature),
      "missing {feature}: {:?}",
      out.report.entries
    );
  }
  assert!(out.report.entries.iter().any(|e| e.feature == "settings"));
  assert!(matches!(
    convert_with_report(vtt, Format::Vtt, Format::Srt, &strict()),
    Err(ConversionError::Rejected(_))
  ));
}

#[cfg(feature = "whisper")]
#[test]
fn whisper_precision_and_metadata() {
  let input = br#"{"segments":[{"start":1.125,"end":2,"text":"Hello"}]}"#;
  let out = convert_with_report(input, Format::Whisper, Format::Srt, &strict()).unwrap();
  assert!(
    String::from_utf8(out.output)
      .unwrap()
      .contains("00:00:01,125")
  );
  let rich=br#"{"language":"en","segments":[{"start":1.1254,"end":2,"text":"Hello","words":[{"word":"Hello"}]}]}"#;
  let Err(ConversionError::Rejected(report)) =
    convert_with_report(rich, Format::Whisper, Format::Srt, &strict())
  else {
    panic!()
  };
  for key in ["language", "words", "source_precision"] {
    assert!(report.entries.iter().any(|e| e.feature == key), "{key}");
  }
}

#[cfg(feature = "sbv")]
#[test]
fn sbv_continuation_is_preserved_but_requires_review() {
  let input = b"0:00:01.000,0:00:02.000\nFirst\nSecond\n\n0:00:03.000,0:00:04.000\nThird\n";
  let out = convert_with_report(input, Format::Sbv, Format::Srt, &Default::default()).unwrap();
  assert_eq!(
    out.output,
    b"1\n00:00:01,000 --> 00:00:02,000\nFirst\nSecond\n\n2\n00:00:03,000 --> 00:00:04,000\nThird\n"
  );
  assert!(!out.report.complete);
  assert!(
    out
      .report
      .entries
      .iter()
      .any(|e| e.unit == "line" && e.examples == [3] && e.result == "unverified")
  );
  let Err(ConversionError::Rejected(report)) =
    convert_with_report(input, Format::Sbv, Format::Srt, &strict())
  else {
    panic!("ambiguous continuation should fail strict");
  };
  assert_eq!(out.report.entries, report.entries);
  let clean = b"0:00:01.000,0:00:02.000,\r\nFirst, second\r\n\r\n0:00:03.000,0:00:04.000,Third\n";
  assert!(convert_with_report(clean, Format::Sbv, Format::Srt, &strict()).is_ok());
}

#[cfg(all(feature = "cli", feature = "sbv", not(target_arch = "wasm32")))]
#[test]
fn strict_sbv_json_preserves_destination() {
  let dir = tempfile::tempdir().unwrap();
  let src = dir.path().join("src.sbv");
  let dst = dir.path().join("out.srt");
  std::fs::write(&src, b"0:00:01.000,0:00:02.000\nFirst\nSecond\n").unwrap();
  std::fs::write(&dst, b"old file").unwrap();
  let output = std::process::Command::new(env!("CARGO_BIN_EXE_subtitler"))
    .arg("convert")
    .arg(src)
    .arg(&dst)
    .args(["--strict", "--json"])
    .output()
    .unwrap();
  assert!(!output.status.success());
  assert_eq!(std::fs::read(&dst).unwrap(), b"old file");
  let report: Report = serde_json::from_slice(&output.stdout).unwrap();
  assert!(report.rejected && !report.complete);
}

#[cfg(feature = "vtt")]
#[test]
fn srt_audits_coordinates_only_on_timing_lines_and_flags_orphans() {
  let clean = "1\n00:00:01,000 --> 00:00:02,000\nRead X1:10 --> X2:90\n";
  assert!(convert_with_report(clean.as_bytes(), Format::Srt, Format::Vtt, &strict()).is_ok());
  let coords = format!("{clean}\n2\n00:00:03,000 --> 00:00:04,000 X1:10 X2:90 Y1:15 Y2:30\nHi\n");
  let Err(ConversionError::Rejected(report)) =
    convert_with_report(coords.as_bytes(), Format::Srt, Format::Vtt, &strict())
  else {
    panic!("SRT position discarded");
  };
  assert!(report.entries.iter().any(|e| e.feature == "position"
    && e.result == "dropped"
    && e.stage == "projection"
    && e.examples == [2]));
  let orphan = format!("{clean}\nLost\n");
  let Err(ConversionError::Rejected(report)) =
    convert_with_report(orphan.as_bytes(), Format::Srt, Format::Vtt, &strict())
  else {
    panic!("orphan SRT text discarded");
  };
  assert!(
    report
      .entries
      .iter()
      .any(|e| e.unit == "line" && e.examples == [5])
  );
}

#[cfg(feature = "sbv")]
#[test]
fn sbv_missing_body_does_not_swallow_next_cue() {
  let input = b"0:00:01.000,0:00:02.000\n0:00:03.000,0:00:04.000,Third\n";
  let out = convert_with_report(input, Format::Sbv, Format::Srt, &Default::default()).unwrap();
  assert_eq!(out.output, b"1\n00:00:03,000 --> 00:00:04,000\nThird\n");
  assert!(!out.report.complete);
  assert!(convert_with_report(input, Format::Sbv, Format::Srt, &strict()).is_err());
}

#[cfg(feature = "vtt")]
#[test]
fn vtt_entities_are_decoded_once_and_strict_allows_equivalence() {
  let input =
    b"WEBVTT\n\n00:00:01.000 --> 00:00:02.000\nA&nbsp;B &#x4F60;&#22909; &rlm;abc &amp;lt;\n";
  let out = convert_with_report(input, Format::Vtt, Format::Srt, &strict()).unwrap();
  assert_eq!(
    String::from_utf8(out.output).unwrap(),
    "1\n00:00:01,000 --> 00:00:02,000\nA\u{a0}B 你好 \u{200f}abc &lt;\n"
  );
  assert!(out.report.complete && !out.report.rejected);
  assert!(
    out
      .report
      .entries
      .iter()
      .any(|e| e.feature == "entities" && e.result == "converted" && e.examples == [1])
  );
  let styled = b"WEBVTT\n\n00:00:01.000 --> 00:00:02.000\n<v Jane Doe><c.loud><i.hot>A&amp;B</i></c> <ruby>cat<rt>kat</rt></ruby></v>\n";
  let out = convert_with_report(styled, Format::Vtt, Format::Srt, &Default::default()).unwrap();
  assert_eq!(out.output, b"1\n00:00:01,000 --> 00:00:02,000\nA&B cat\n");
  for feature in ["voice", "class", "inline_style", "ruby"] {
    assert!(
      out
        .report
        .entries
        .iter()
        .any(|e| e.feature == feature && e.result == "dropped" && e.count == 1),
      "{:?}",
      out.report.entries
    );
  }
  assert!(matches!(
    convert_with_report(styled, Format::Vtt, Format::Srt, &strict()),
    Err(ConversionError::Rejected(_))
  ));
}

#[cfg(feature = "vtt")]
#[test]
fn vtt_shift_keeps_interleaved_notes_in_place() {
  let input = "WEBVTT\n\nNOTE before\n\nid\n00:00:01.000 --> 00:00:02.000 line:20%\nFirst\n\nNOTE middle\n00:00:01.000 --> 00:00:02.000\n\nNOTE another\n\n00:00:03.000 --> 00:00:04.000\nSecond\n\nNOTE after\n";
  let opts = ConvertOptions {
    shift: Some(250),
    ..strict()
  };
  let out = convert_with_report(input.as_bytes(), Format::Vtt, Format::Vtt, &opts).unwrap();
  let expected = input
    .replacen("01.000 --> 00:00:02.000", "01.250 --> 00:00:02.250", 1)
    .replace("03.000 --> 00:00:04.000", "03.250 --> 00:00:04.250");
  assert_eq!(String::from_utf8(out.output).unwrap(), expected);
  assert!(out.report.entries.is_empty());
}

#[cfg(feature = "ass")]
#[test]
fn ass_to_srt_omits_comments_and_overrides_but_keeps_source_ordinals() {
  let input = br#"[Script Info]
ScriptType: v4.00+
[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
Comment: 0,0:00:00.00,0:00:01.00,Default,,0,0,0,,Do not publish
Dialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,{\pos(20,30)\b1}Hello\Nthere
Comment: 0,0:00:02.00,0:00:03.00,Default,,0,0,0,,Hidden
Dialogue: 0,0:00:03.00,0:00:04.00,Default,Ann,0,0,0,,{\p1}m 0 0 l 1 1{\p0}Bye
"#;
  let out = convert_with_report(input, Format::Ass, Format::Srt, &Default::default()).unwrap();
  assert_eq!(
    String::from_utf8(out.output).unwrap(),
    "1\n00:00:01,000 --> 00:00:02,000\nHello\nthere\n\n2\n00:00:03,000 --> 00:00:04,000\nBye\n"
  );
  let r = out.report;
  assert_eq!(r.evidence.input_cues, 4);
  assert_eq!(r.evidence.output_cues, Some(2));
  assert_eq!(r.evidence.exact_text, 2);
  for (feature, examples) in [
    ("comment", vec![1, 3]),
    ("position", vec![2]),
    ("inline_style", vec![2]),
    ("actor", vec![4]),
  ] {
    assert!(
      r.entries
        .iter()
        .any(|e| e.feature == feature && e.result == "dropped" && e.examples == examples),
      "{:?}",
      r.entries
    );
  }
  assert!(!r.entries.iter().any(|e| e.feature == "cue_count"));
  let Err(ConversionError::Rejected(rejection)) =
    convert_with_report(input, Format::Ass, Format::Srt, &strict())
  else {
    panic!()
  };
  assert_eq!(rejection.entries, r.entries);
}

#[cfg(all(
  feature = "cli",
  feature = "vtt",
  feature = "ass",
  feature = "sbv",
  not(target_arch = "wasm32")
))]
#[test]
fn cli_reporting_does_not_change_srt_dialogue() {
  let dir = tempfile::tempdir().unwrap();
  let dst = dir.path().join("out.srt");
  let cases = [
    (
      "ass",
      "[Script Info]\nScriptType: v4.00+\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nComment: 0,0:00:00.00,0:00:01.00,Default,,0,0,0,,Hidden\nDialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,{\\an8}Hello\\NWorld\n",
    ),
    (
      "vtt",
      "WEBVTT\n\n00:00:01.000 --> 00:00:02.000\n<c.green>Hell&#111;</c>\nWorld\n",
    ),
    ("sbv", "0:00:01.000,0:00:02.000\nHello\nWorld\n"),
  ];
  for (ext, content) in cases {
    let src = dir.path().join(format!("input.{ext}"));
    std::fs::write(&src, content).unwrap();
    for json in [false, true] {
      let mut cmd = std::process::Command::new(env!("CARGO_BIN_EXE_subtitler"));
      cmd.arg("convert").arg(&src).arg(&dst);
      if json {
        cmd.arg("--json");
      }
      let result = cmd.output().unwrap();
      assert!(result.status.success(), "{ext}: {:?}", result.stderr);
      if json {
        let report: Report = serde_json::from_slice(&result.stdout).unwrap();
        assert_eq!(report.evidence.output_cues, Some(1));
        assert!(!report.entries.is_empty());
      } else {
        assert!(result.stdout.is_empty());
      }
      assert_eq!(
        std::fs::read_to_string(&dst).unwrap(),
        "1\n00:00:01,000 --> 00:00:02,000\nHello\nWorld\n",
        "{ext} json={json}"
      );
    }
  }
}

#[cfg(all(feature = "cli", feature = "vtt", not(target_arch = "wasm32")))]
#[test]
fn cli_plain_shift_retains_notes_and_identifiers() {
  let dir = tempfile::tempdir().unwrap();
  let src = dir.path().join("src.vtt");
  let text = "WEBVTT\n\nintro\n00:00:01.000 --> 00:00:02.000\nHi\n\nNOTE after\n";
  std::fs::write(&src, text).unwrap();
  let out = std::process::Command::new(env!("CARGO_BIN_EXE_subtitler"))
    .arg("convert")
    .arg(src)
    .args(["-", "--to", "vtt", "--shift", "250"])
    .output()
    .unwrap();
  assert!(out.status.success());
  assert_eq!(
    String::from_utf8(out.stdout).unwrap(),
    text.replace(".000", ".250")
  );
}
