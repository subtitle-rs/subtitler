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
      if src.format != dst.format && src.audit == "partial" {
        assert!(!report.complete)
      }
      if src.format == Srt && dst.format == EbuStl {
        assert!(report.entries.iter().any(|e| e.feature == "timing"))
      }
    }
  }
}
