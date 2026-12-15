//! Deterministic read-only quality checks. Cue indices are zero-based.
use crate::{
  Guideline, Subtitle, SubtitleFile, SubtitleFormat,
  model::{ValidationIssue, frames_to_ms},
};
use serde::{Deserialize, Serialize};

pub(crate) fn trim_at_cut(sub: &mut Subtitle, cut: u64, guard_lo: u64, guard_hi: u64) {
  let (s, e) = (sub.start, sub.end);
  if s < cut && e > cut {
    // Spans the cut: keep the larger side of the guard zone.
    let before_side = guard_lo.saturating_sub(s);
    let after_side = e.saturating_sub(guard_hi);
    if before_side >= after_side {
      if guard_lo > s {
        sub.end = guard_lo;
      }
    } else if guard_hi < e {
      sub.start = guard_hi;
    }
  } else if e > guard_lo && e <= cut && s < guard_lo {
    // Ends inside the before-guard zone.
    sub.end = guard_lo;
  } else if s >= cut && s < guard_hi && e > guard_hi {
    // Starts inside the after-guard zone.
    sub.start = guard_hi;
  }
}
pub fn issue_kind(issue: &crate::model::ValidationIssue) -> &'static str {
  use crate::model::ValidationIssue::*;
  match issue {
    Overlap { .. } => "OVERLAP",
    NegativeDuration { .. } => "NEG_DUR",
    ZeroDuration { .. } => "ZERO_DUR",
    DecreasingStartTime { .. } => "DECR_START",
    TooLongGap { .. } => "LONG_GAP",
    TextTooLong { .. } => "LONG_TEXT",
    CpsTooHigh { .. } => "HIGH_CPS",
    TooShortDuration { .. } => "SHORT_DUR",
    TooLongDuration { .. } => "LONG_DUR",
    TooShortGap { .. } => "SHORT_GAP",
    LineCountExceeded { .. } => "MANY_LINES",
    ImscMissingAttribute { .. } => "IMSC_MISSING",
    ImscProhibited { .. } => "IMSC_PROHIBITED",
  }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Shots {
  pub source: String,
  pub cuts_ms: Vec<u64>,
  pub fps: f64,
  pub before_frames: u64,
  pub after_frames: u64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rules {
  pub guideline: Option<Guideline>,
  pub max_chars: usize,
  pub max_cps: f64,
  pub max_gap_ms: Option<u64>,
  pub min_gap_ms: u64,
  pub shots: Option<Shots>,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct Finding {
  pub index: usize,
  pub rule: String,
  pub description: String,
  pub severity: String,
  pub details: serde_json::Value,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct Report {
  pub schema_version: u8,
  pub rules: Rules,
  pub findings: Vec<Finding>,
}

pub fn evaluate(file: &SubtitleFile, rules: &Rules) -> anyhow::Result<Report> {
  use ValidationIssue::*;
  anyhow::ensure!(
    rules.max_cps.is_finite() && rules.max_cps > 0.,
    "invalid CPS"
  );
  let subs = file.subtitles();
  let mut effective = rules.clone();
  // Use the same per-line and minimum-gap rules even without a preset.
  // Keep the legacy validate_extended API's per-cue semantics separate.
  let mut fallback = Guideline {
    name: String::new(),
    max_lines: 0,
    min_duration_ms: 0,
    max_duration_ms: 0,
    max_cps: 0.,
    max_chars_per_line: 0,
    min_gap_ms: 0,
  };
  let guideline = effective.guideline.as_mut().unwrap_or(&mut fallback);
  guideline.max_cps = rules.max_cps;
  guideline.max_chars_per_line = rules.max_chars;
  guideline.min_gap_ms = rules.min_gap_ms;
  let mut issues = file.validate_guideline(guideline);
  if let Some(max_gap) = rules.max_gap_ms {
    // Match guideline ordering without changing the caller's cue indices.
    let mut order: Vec<_> = (0..subs.len()).collect();
    order.sort_by_key(|&i| (subs[i].start, subs[i].end));
    for pair in order.windows(2) {
      let (previous, current) = (pair[0], pair[1]);
      let gap_ms = subs[current].start.saturating_sub(subs[previous].end);
      if gap_ms > max_gap {
        issues.push(TooLongGap {
          index: current,
          prev_end: subs[previous].end,
          curr_start: subs[current].start,
          gap_ms,
        })
      }
    }
  }
  let mut findings = Vec::new();
  for issue in issues {
    let index = match &issue {
      Overlap { index_a, .. } => *index_a,
      NegativeDuration { index, .. }
      | ZeroDuration { index, .. }
      | DecreasingStartTime { index, .. }
      | TooLongGap { index, .. }
      | TextTooLong { index, .. }
      | CpsTooHigh { index, .. }
      | TooShortDuration { index, .. }
      | TooLongDuration { index, .. }
      | TooShortGap { index, .. }
      | LineCountExceeded { index, .. } => *index,
      ImscMissingAttribute { .. } | ImscProhibited { .. } => continue,
    };
    findings.push(Finding {
      index,
      rule: issue_kind(&issue).into(),
      description: issue.description(),
      severity: "error".into(),
      details: serde_json::to_value(issue)?,
    })
  }
  if let Some(shots) = &mut effective.shots {
    anyhow::ensure!(
      !shots.cuts_ms.is_empty() && shots.fps.is_finite() && shots.fps > 0.,
      "expected cuts and positive finite FPS"
    );
    shots.cuts_ms.sort_unstable();
    shots.cuts_ms.dedup();
    let before = frames_to_ms(shots.before_frames, shots.fps);
    let after = frames_to_ms(shots.after_frames, shots.fps);
    for (index, sub) in subs.iter().enumerate() {
      // Sorted, deduplicated cuts let us skip non-intersecting guards.
      let first = shots
        .cuts_ms
        .partition_point(|&cut| cut.saturating_add(after) <= sub.start);
      for &cut in &shots.cuts_ms[first..] {
        let lo = cut.saturating_sub(before);
        if lo >= sub.end {
          break;
        }
        let hi = cut.saturating_add(after);
        let mut adjusted = sub.clone();
        trim_at_cut(&mut adjusted, cut, lo, hi);
        let suggested = (adjusted != *sub).then_some([adjusted.start, adjusted.end]);
        findings.push(Finding {
          index,
          rule: "SHOT_GUARD".into(),
          severity: "error".into(),
          description: format!("cue {index} intersects shot guard at {cut} ms"),
          details: serde_json::json!({
            "cut_ms":cut,
            "guard_ms":[lo,hi],
            "actual_ms":[sub.start,sub.end],
            "suggested_ms":suggested
          }),
        });
      }
    }
  }
  findings.sort_by(|a, b| (a.index, &a.rule).cmp(&(b.index, &b.rule)));
  Ok(Report {
    schema_version: 1,
    rules: effective,
    findings,
  })
}
