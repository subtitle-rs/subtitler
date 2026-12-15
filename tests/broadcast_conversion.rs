//! Broadcast-specific loss cases use independent source bytes.
#![cfg(any(
  feature = "sami",
  feature = "scc",
  feature = "ebu_stl",
  feature = "srt"
))]
#[cfg(any(feature = "sami", feature = "scc", feature = "ebu_stl"))]
#[cfg(all(feature = "sami", feature = "srt"))]
#[test]
fn sami_class_styles_are_reported() {
  use subtitler::{Format, conversion::*};
  let source=b"<SAMI><HEAD><STYLE>.ENCC { color: red; }</STYLE></HEAD><BODY><SYNC Start=1000><P Class=ENCC>Hello</P></SYNC><SYNC Start=2000><P Class=ENCC>World</P></SYNC></BODY></SAMI>";
  let report = convert_with_report(source, Format::Sami, Format::Mpl2, &Default::default())
    .unwrap()
    .report;
  assert!(
    report
      .entries
      .iter()
      .any(|e| e.feature == "class_styles" && e.result == "unverified")
  );
}
#[cfg(all(feature = "scc", feature = "srt"))]
#[test]
fn scc_headers_and_unsupported_control_streams_fail_closed() {
  use subtitler::{Format, conversion::*};
  let source =
    b"Scenarist_SCC V1.0\n\n00:00:01:00\t9420 94ad 4865 6c6c 6f2e 942f\n00:00:02:00\t942c\n";
  let report = convert_with_report(source, Format::Scc, Format::Srt, &Default::default())
    .unwrap()
    .report;
  assert!(report.entries.iter().any(|e| e.feature == "header"));
}
#[cfg(all(feature = "ebu_stl", feature = "srt"))]
#[test]
fn stl_position_extensions_are_reported() {
  use subtitler::{Format, conversion::*};
  let cue = subtitler::Subtitle::new(1000, 2000, "hello");
  let mut bytes = subtitler::ebu_stl::to_string(std::slice::from_ref(&cue));
  bytes[1024 + 14] = 42;
  let report = convert_with_report(&bytes, Format::EbuStl, Format::Srt, &Default::default())
    .unwrap()
    .report;
  assert!(
    report
      .entries
      .iter()
      .any(|e| e.feature == "vertical_position")
  );
}
