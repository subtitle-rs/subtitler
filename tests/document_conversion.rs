//! Independent document fixtures. The expected output is the input with
//! only explicit clock values or root namespace declarations changed.
#![cfg(any(feature = "ass", feature = "ttml"))]
use subtitler::{Format, conversion::*};

fn shift() -> ConvertOptions {
  ConvertOptions {
    shift: Some(250),
    strict: true,
    ..Default::default()
  }
}

#[cfg(feature = "ass")]
#[test]
fn preserve_ass_events_and_unknown_sections() {
  let input = "[Script Info]\r\nTitle: 0:00:01.00\r\nScriptType: v4.00+\r\n[Custom]\r\nDo not edit\r\n[Events]\r\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\r\nDialogue: 3,0:00:01.00,0:00:02.00,Default,Ben,12,4,9,,{\\an8}Hi, there 0:00:01.00\r\nComment: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,note\r\n";
  let out = convert_with_report(input.as_bytes(), Format::Ass, Format::Ass, &shift()).unwrap();
  assert_eq!(
    out.output,
    input
      .replace(",0:00:01.00,0:00:02.00,", ",0:00:01.25,0:00:02.25,")
      .as_bytes()
  );
  let opts = ConvertOptions {
    shift: Some(1),
    ..shift()
  };
  let Err(ConversionError::Rejected(r)) =
    convert_with_report(input.as_bytes(), Format::Ass, Format::Ass, &opts)
  else {
    panic!()
  };
  assert!(r.entries.iter().any(|e| e.feature == "timing"));
}
#[cfg(feature = "ssa")]
#[test]
fn keep_ssa_dialect_and_field_order() {
  let input = "[Script Info]\nScriptType: v4.00\n[Events]\nFormat: Marked, End, Start, Text, Name\nDialogue: Marked=0,0:00:02.00,0:00:01.00,Hello, world,Ben\n";
  let out = convert_with_report(input.as_bytes(), Format::Ssa, Format::Ssa, &shift()).unwrap();
  assert_eq!(out.output, input.replace(".00,", ".25,").as_bytes());
}
#[cfg(feature = "ttml")]
const XML: &str = r#"<tt xmlns="http://www.w3.org/ns/ttml" xmlns:tts="http://www.w3.org/ns/ttml#styling" xml:lang="zh"><head><styling><style xml:id="s" tts:color="red"/></styling><layout><region xml:id="r" tts:origin="10% 70%" tts:extent="80% 15%"/></layout></head><body><div><p begin="00:00:01.000" end="00:00:02.000" style="s" region="r">你好 &amp; hello</p></div></body></tt>"#;
#[cfg(feature = "ttml")]
#[test]
fn preserve_xml_style_layout_and_language() {
  let out = convert_with_report(XML.as_bytes(), Format::Ttml, Format::Ttml, &shift()).unwrap();
  assert_eq!(out.output, XML.replace(".000\"", ".250\"").as_bytes());
}
#[cfg(feature = "dfxp")]
#[test]
fn dfxp_roundtrip_changes_only_namespace() {
  let dfxp = XML.replace("ns/ttml", "2006/10/ttaf1");
  let opts = ConvertOptions {
    strict: true,
    ..Default::default()
  };
  let out = convert_with_report(XML.as_bytes(), Format::Ttml, Format::Dfxp, &opts).unwrap();
  assert_eq!(out.output, dfxp.as_bytes());
  let back = convert_with_report(&out.output, Format::Dfxp, Format::Ttml, &opts).unwrap();
  assert_eq!(back.output, XML.as_bytes());
}
#[cfg(feature = "itt")]
#[test]
fn itt_language_and_profile() {
  let out = convert_with_report(XML.as_bytes(), Format::Ttml, Format::Itt, &shift()).unwrap();
  let doc =
    subtitler::ttml::TtmlDocument::parse(std::str::from_utf8(&out.output).unwrap()).unwrap();
  assert_eq!(doc.language(), Some("zh"));
  assert_eq!(doc.profile(), Some(subtitler::itt::ITT_PROFILE));
  assert_eq!(doc.subtitles[0].start, 1250);
}
#[cfg(all(feature = "ttml", feature = "srt"))]
#[test]
fn plain_target_names_lost_language_and_style() {
  let out = convert_with_report(
    XML.as_bytes(),
    Format::Ttml,
    Format::Srt,
    &Default::default(),
  )
  .unwrap();
  for key in ["language", "color", "position"] {
    assert!(
      out
        .report
        .entries
        .iter()
        .any(|e| e.feature == key && e.result == "dropped"),
      "{key}: {:?}",
      out.report.entries
    );
  }
}
#[cfg(feature = "dfxp")]
#[test]
fn refuse_unknown_xml_vocabulary_and_nested_timing() {
  for input in [
    XML.replace("<head>", "<head><extra/>"),
    XML.replace("<div>", "<div begin=\"00:00:01.000\">"),
  ] {
    assert!(matches!(
      convert_with_report(input.as_bytes(), Format::Ttml, Format::Dfxp, &shift()),
      Err(ConversionError::Rejected(_))
    ));
  }
}
#[cfg(all(feature = "ass", feature = "srt"))]
#[test]
fn ass_reports_non_default_event_data() {
  let input = "[Script Info]\nScriptType: v4.00+\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 3,0:00:01.00,0:00:02.00,Default,Ben,12,0,0,Banner,Hello, world\n";
  let out = convert_with_report(
    input.as_bytes(),
    Format::Ass,
    Format::Srt,
    &Default::default(),
  )
  .unwrap();
  for key in ["layer", "margins", "effect", "actor"] {
    assert!(
      out
        .report
        .entries
        .iter()
        .any(|e| e.feature == key && e.result == "dropped"),
      "{key}: {:?}",
      out.report.entries
    );
  }
}
#[cfg(feature = "ass")]
#[test]
fn default_ass_headers_do_not_fail_strict_shift() {
  let input = "[Script Info]\nTitle: <untitled>\nScriptType: v4.00+\nPlayResX: 384\nPlayResY: 288\nWrapStyle: 0\n\n[V4+ Styles]\nStyle: Default,Arial,48,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,2,2,10,10,10,1\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,Hello\n";
  assert!(convert_with_report(input.as_bytes(), Format::Ass, Format::Ass, &shift()).is_ok());
}
#[cfg(all(feature = "ttml", feature = "ass"))]
#[test]
fn ordinary_language_and_style_are_retained_to_ass() {
  let report = convert_with_report(
    XML.as_bytes(),
    Format::Ttml,
    Format::Ass,
    &Default::default(),
  )
  .unwrap()
  .report;
  assert!(report.entries.iter().any(|e| e.feature == "language"));
  assert!(report.entries.iter().any(|e| e.feature == "color"));
}
