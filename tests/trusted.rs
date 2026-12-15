#![cfg(all(
  not(target_arch = "wasm32"),
  feature = "cli",
  feature = "srt",
  feature = "vtt",
  feature = "ebu_stl"
))]
use std::process::Command;
const VTT: &str =
  "WEBVTT\n\nNOTE x\n\nid\n00:00:01.000 --> 00:00:02.000\n<ruby>Hello<rt>hi</rt></ruby>\n";
#[test]
fn strict_preserves_destination() {
  let dir = tempfile::tempdir().unwrap();
  let src = dir.path().join("a.vtt");
  let dst = dir.path().join("a.srt");
  std::fs::write(&src, VTT).unwrap();
  std::fs::write(&dst, "original").unwrap();
  let out = Command::new(env!("CARGO_BIN_EXE_subtitler"))
    .arg("convert")
    .arg(src)
    .arg(&dst)
    .args(["--strict", "--json"])
    .output()
    .unwrap();
  assert!(!out.status.success());
  assert_eq!(std::fs::read_to_string(dst).unwrap(), "original");
  let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
  for key in ["note", "identifier", "ruby"] {
    assert!(
      report["entries"]
        .as_array()
        .unwrap()
        .iter()
        .any(|v| v["feature"] == key)
    );
  }
}
#[test]
fn native_stl() {
  use subtitler::SubtitleFormat;
  let dir = tempfile::tempdir().unwrap();
  let src = dir.path().join("a.srt");
  let dst = dir.path().join("a.stl");
  let fixture = "1\n00:00:01,000 --> 00:00:02,000\nHello\n";
  let repeated = (fixture.to_owned() + "\n").repeat(128);
  let data = repeated.as_str();
  std::fs::write(&src, data).unwrap();
  assert!(
    Command::new(env!("CARGO_BIN_EXE_subtitler"))
      .arg("convert")
      .arg(src)
      .arg(&dst)
      .status()
      .unwrap()
      .success()
  );
  let bytes = std::fs::read(dst).unwrap();
  assert_eq!(
    bytes,
    subtitler::ebu_stl::to_string(subtitler::srt::parse_content(data).unwrap().subtitles())
  );
  assert_eq!(
    subtitler::ebu_stl::parse_content(&bytes)
      .unwrap()
      .subtitles()
      .len(),
    128
  );
}
#[test]
fn plain_and_identity() {
  use subtitler::{Format::*, conversion::*};
  let opts = ConvertOptions {
    strict: true,
    ..Default::default()
  };
  assert_eq!(
    convert_with_report(VTT.as_bytes(), Vtt, Vtt, &opts)
      .unwrap()
      .output,
    VTT.as_bytes()
  );
  let plain = b"WEBVTT\n\n00:00:01.000 --> 00:00:02.000\nHello\n";
  assert!(
    convert_with_report(plain, Vtt, Srt, &opts)
      .unwrap()
      .report
      .entries
      .is_empty()
  );
}
#[test]
fn matrix_reports() {
  use subtitler::{Format::*, conversion::*};
  let plain = b"1\n00:00:01,123 --> 00:00:02,456\nHello\n";
  for src in capabilities() {
    let bytes = convert_with_report(plain, Srt, src.format, &Default::default())
      .unwrap()
      .output;
    for dst in capabilities() {
      let out = convert_with_report(&bytes, src.format, dst.format, &Default::default()).unwrap();
      let report: Report =
        serde_json::from_slice(&serde_json::to_vec(&out.report).unwrap()).unwrap();
      assert_eq!(report, out.report);
      let strict = convert_with_report(
        &bytes,
        src.format,
        dst.format,
        &ConvertOptions {
          strict: true,
          ..Default::default()
        },
      );
      if report.entries.is_empty() {
        assert_eq!(strict.unwrap().output, out.output);
      } else {
        let Err(ConversionError::Rejected(refusal)) = strict else {
          panic!("strict accepted {:?} to {:?}", src.format, dst.format)
        };
        assert!(refusal.rejected);
        assert_eq!(refusal.entries, report.entries);
      }
      if src.format == dst.format {
        assert_eq!(bytes, out.output)
      }
      #[cfg(all(
        feature = "ass",
        feature = "ssa",
        feature = "subviewer",
        feature = "lrc",
        feature = "microdvd",
        feature = "spruce",
        feature = "mpl2",
        feature = "scc"
      ))]
      if src.format == Srt
        && matches!(
          dst.format,
          Ass | Ssa | SubViewer | Lrc | MicroDvd | Spruce | Mpl2 | Scc
        )
      {
        assert!(
          report.entries.iter().any(|e| e.feature == "timing"),
          "{:?}: {:?}",
          dst.format,
          report
        );
      }
      if report
        .entries
        .iter()
        .any(|entry| entry.result == "unverified")
      {
        assert!(!report.complete, "{:?}: {:?}", src.format, report);
      }
      if src.format == Srt && dst.format == EbuStl {
        assert!(report.entries.iter().any(|e| e.feature == "timing"))
      }
    }
  }
}
#[test]
fn rich_vtt_shift_keeps_document() {
  use subtitler::{Format::*, conversion::*};
  let input = VTT.replace("NOTE x", "STYLE\n::cue {color: lime}\n\nNOTE x");
  let opts = ConvertOptions {
    strict: true,
    shift: Some(250),
    from_words: false,
  };
  let out = convert_with_report(input.as_bytes(), Vtt, Vtt, &opts).unwrap();
  let doc = subtitler::vtt::parse_document(std::str::from_utf8(&out.output).unwrap()).unwrap();
  assert_eq!(doc.blocks.len(), 2);
  assert_eq!(doc.cues[0].start, 1250);
  assert_eq!(doc.cues[0].id.as_deref(), Some("id"));
  assert!(doc.cues[0].text.contains("<ruby>"));
}
#[test]
fn nonsequential_indexes_reported() {
  use subtitler::{Format::*, conversion::*};
  let input = b"99\n00:00:01,000 --> 00:00:02,000\nHello\n";
  let out = convert_with_report(input, Srt, Vtt, &Default::default()).unwrap();
  assert!(out.report.entries.iter().any(|e| e.feature == "identifier"));
}
#[test]
fn json_stdout_conflict_and_empty_qc() {
  let dir = tempfile::tempdir().unwrap();
  let src = dir.path().join("a.srt");
  std::fs::write(&src, "1\n00:00:01,000 --> 00:00:03,000\nHello\n").unwrap();
  let out = Command::new(env!("CARGO_BIN_EXE_subtitler"))
    .arg("convert")
    .arg(&src)
    .args(["-", "--json", "--to", "vtt"])
    .output()
    .unwrap();
  assert!(!out.status.success() && out.stdout.is_empty());
  let out = Command::new(env!("CARGO_BIN_EXE_subtitler"))
    .arg("validate")
    .arg(src)
    .args([
      "--qc",
      "--json",
      "--guideline",
      "netflix",
      "--min-gap",
      "150",
    ])
    .output()
    .unwrap();
  assert!(out.status.success());
  let r: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
  assert_eq!(r["findings"], serde_json::json!([]));
  assert_eq!(r["rules"]["guideline"]["min_gap_ms"], 150);
}
#[cfg(feature = "lrc")]
#[test]
fn lrc_shift_uses_edited_cues() {
  use subtitler::{Format::*, conversion::*};
  let input = b"[00:01.00]Hello\n[00:03.00]World\n";
  let out = convert_with_report(
    input,
    Lrc,
    Lrc,
    &ConvertOptions {
      shift: Some(1000),
      ..Default::default()
    },
  )
  .unwrap();
  assert!(
    String::from_utf8(out.output)
      .unwrap()
      .contains("[00:02.00]Hello")
  );
}
#[cfg(feature = "lrc")]
#[test]
fn lrc_cli_retains_grouped_timestamps() {
  let dir = tempfile::tempdir().unwrap();
  let src = dir.path().join("a.lrc");
  std::fs::write(&src, "[00:01.00][00:03.00]Hi\n").unwrap();
  for flags in [vec![], vec!["--report"]] {
    let out = Command::new(env!("CARGO_BIN_EXE_subtitler"))
      .arg("convert")
      .arg(&src)
      .args(["-", "--to", "lrc", "--shift", "1000"])
      .args(flags)
      .output()
      .unwrap();
    assert!(out.status.success());
    assert_eq!(
      String::from_utf8(out.stdout).unwrap(),
      "[00:02.00][00:04.00]Hi\n"
    );
  }
}
#[test]
fn dry_run_reports_without_writing() {
  let dir = tempfile::tempdir().unwrap();
  let src = dir.path().join("a.vtt");
  let dst = dir.path().join("a.srt");
  std::fs::write(&src, VTT).unwrap();
  let run = |args: &[&str]| {
    Command::new(env!("CARGO_BIN_EXE_subtitler"))
      .arg("convert")
      .arg(&src)
      .args(["--dry-run", "--json"])
      .args(args)
      .output()
      .unwrap()
  };
  let preview = run(&["--to", "srt"]);
  assert!(preview.status.success());
  let r: serde_json::Value = serde_json::from_slice(&preview.stdout).unwrap();
  assert_eq!(r["evidence"]["input_cues"], 1);
  assert_eq!(r["evidence"]["output_cues"], 1);
  assert_eq!(r["evidence"]["exact_timing"], 1);
  assert!(run(&[dst.to_str().unwrap()]).status.success());
  assert!(!dst.exists());
  std::fs::write(&dst, "keep").unwrap();
  assert!(!run(&[dst.to_str().unwrap(), "--strict"]).status.success());
  assert_eq!(std::fs::read_to_string(dst).unwrap(), "keep");
}
