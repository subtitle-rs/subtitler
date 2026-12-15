//! Broadcast-specific loss cases use independent source bytes.
#![cfg(any(
  feature = "sami",
  feature = "scc",
  feature = "ebu_stl",
  feature = "srt"
))]
#[cfg(all(feature = "subviewer", feature = "srt"))]
#[test]
fn subviewer_unconsumed_text_is_refused() {
  use subtitler::{Format, conversion::*};
  let source = b"[SUBTITLE]\n00:00:01.00,00:00:02.00\nHello\nextra line\n";
  let Err(ConversionError::Rejected(report)) = convert_with_report(
    source,
    Format::SubViewer,
    Format::Srt,
    &ConvertOptions {
      strict: true,
      ..Default::default()
    },
  ) else {
    panic!("unconsumed SubViewer text must be audited")
  };
  assert!(
    report
      .entries
      .iter()
      .any(|entry| entry.feature == "document")
  );
}
#[cfg(all(feature = "sami", feature = "srt"))]
#[test]
fn sami_class_styles_are_reported() {
  use subtitler::{Format, conversion::*};
  let source=b"<SAMI><HEAD><STYLE>.ENCC { color: red; }</STYLE></HEAD><BODY><SYNC Start=1000><P Class=ENCC>Hello</P></SYNC><SYNC Start=2000><P Class=ENCC>World</P></SYNC></BODY></SAMI>";
  let report = convert_with_report(source, Format::Sami, Format::Srt, &Default::default())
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
#[cfg(all(feature = "subviewer", feature = "srt"))]
#[test]
fn subviewer_header_and_centiseconds_are_audited() {
  use subtitler::{Format, conversion::*};
  let source=b"[INFORMATION]\n[TITLE]Broadcast\n[END INFORMATION]\n[SUBTITLE]\n00:00:01.23,00:00:02.34\nHello\n";
  let report = convert_with_report(source, Format::SubViewer, Format::Srt, &Default::default())
    .unwrap()
    .report;
  assert!(
    report
      .entries
      .iter()
      .any(|e| e.feature == "header" && e.result == "dropped")
  );
  let precise = b"[SUBTITLE]\n00:00:01.23,00:00:02.34\nHello\n";
  let report = convert_with_report(precise, Format::SubViewer, Format::Srt, &Default::default())
    .unwrap()
    .report;
  assert!(
    !report
      .entries
      .iter()
      .any(|e| e.feature == "timing_precision")
  );
}
#[cfg(all(feature = "sami", feature = "srt"))]
#[test]
fn sami_multiple_classes_and_hearing_impaired_markup_are_flagged() {
  use subtitler::{Format, conversion::*};
  let source=b"<SAMI><HEAD><STYLE>.ENCC { color: red; }\n.FRCC { color: blue; }</STYLE></HEAD><BODY><SYNC Start=1000><P Class=ENCC>Hello <u>world</u><br>&amp;</P><P Class=FRCC>Salut</P><P Class=ENCC>Second track</P></SYNC><SYNC Start=2000><P>Done</P></SYNC></BODY></SAMI>";
  let report = convert_with_report(source, Format::Sami, Format::Srt, &Default::default())
    .unwrap()
    .report;
  for feature in [
    "class_styles",
    "class_assignment",
    "markup",
    "multiple_paragraphs",
  ] {
    assert!(
      report.entries.iter().any(|e| e.feature == feature),
      "{feature}: {:?}",
      report.entries
    )
  }
}

#[cfg(feature = "ebu_stl")]
#[test]
fn stl_writer_does_not_claim_cue_position_support() {
  use subtitler::{CuePosition, Format, Subtitle, VerticalAlign, conversion::capabilities};
  let capability = capabilities()
    .into_iter()
    .find(|row| row.format == Format::EbuStl)
    .unwrap();
  let cue = Subtitle::new(1000, 2000, "top");
  let positioned = cue.clone().with_position(CuePosition {
    v_align: VerticalAlign::Top,
    ..Default::default()
  });
  assert_eq!(
    subtitler::ebu_stl::to_string(&[cue]),
    subtitler::ebu_stl::to_string(&[positioned])
  );
  assert!(!capability.writer_features.contains(&"basic_position"));
}

#[cfg(all(feature = "srt", feature = "sami"))]
#[test]
fn sami_spaced_class_attribute_is_not_silently_discarded() {
  use subtitler::{Format, conversion::*};
  let input = b"<SAMI><BODY><SYNC Start=1000><P Class = ENCC>Hello</P></SYNC></BODY></SAMI>";
  let opts = ConvertOptions {
    strict: true,
    ..Default::default()
  };
  let Err(ConversionError::Rejected(r)) =
    convert_with_report(input, Format::Sami, Format::Srt, &opts)
  else {
    panic!("a class assignment should fail strict conversion");
  };
  assert!(r.entries.iter().any(|e| e.feature == "class_assignment"));
}
