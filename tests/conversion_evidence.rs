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
    #[cfg(feature = "sbv")]
    if from == Format::Sbv {
      assert!(result.is_ok());
    } else {
      assert!(result.is_err());
    }
    #[cfg(not(feature = "sbv"))]
    assert!(result.is_err());
  }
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
