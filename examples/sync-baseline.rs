//! Feed a JSON array of [source, reference] subtitle lists on stdin.
use subtitler::{
  Subtitle,
  sync::{SyncOptions, apply_to, plan_sync},
};
fn main() -> anyhow::Result<()> {
  let cases: Vec<(Vec<Subtitle>, Vec<Subtitle>)> = serde_json::from_reader(std::io::stdin())?;
  let options = SyncOptions::default();
  let mut rows = Vec::new();
  for (mut source, reference) in cases {
    let report = plan_sync(&source, &reference, &options);
    apply_to(&mut source.iter_mut().collect::<Vec<_>>(), &report.segments);
    rows.push(serde_json::json!({"report":report,"starts":source.iter().map(|cue|cue.start).collect::<Vec<_>>() }));
  }
  println!(
    "{}",
    serde_json::json!({"options":options,"rows":rows,"version":env!("CARGO_PKG_VERSION")})
  );
  Ok(())
}
