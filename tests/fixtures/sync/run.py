"""Synthetic sync fixtures v1. Original data under the repository license.
Run from the crate root. Ground truth stays outside the Rust process.
"""
import hashlib
import json
import math
from pathlib import Path
import statistics
import subprocess

root = Path(__file__).parent
names = ["shift", "drift", "jump", "deletion", "repetition", "unrelated"]
cases, truth = [], []
for name in names:
    source, reference, expected = [], [], []
    for i in range(24):
        text = f"line {i} {hashlib.sha256(str(i).encode()).hexdigest()[:16]}"
        if name == "repetition" and i % 4 == 0:
            text = "again"
        start = 10000 + 5000 * i
        offset = 1000
        if name == "drift":
            offset += 20 * i
        if name == "jump" and i >= 12:
            offset += 3000
        target = start + offset
        source.append(dict(start=start, end=start + 900, text=text))
        expected.append(target)
        if name == "deletion" and 8 <= i < 12:
            continue
        if name == "unrelated":
            text = "没有共同台词"
        reference.append(dict(start=target, end=target + 900, text=text))
    cases.append([source, reference])
    truth.append(expected)

payload = json.dumps(cases, sort_keys=True).encode()
run = subprocess.run(["cargo", "run", "--quiet", "--example", "sync-baseline"],
                     input=payload, stdout=subprocess.PIPE, check=True)
summary = json.loads(run.stdout)
summary["input_sha256"] = hashlib.sha256(payload).hexdigest()
rows = {}
for name, case, expected, result in zip(names, cases, truth, summary.pop("rows")):
    segments = result["report"]["segments"]
    row = rows[name] = dict(anchors=result["report"]["anchors"], segments=len(segments))
    if name == "unrelated" or not segments:
        row["passed"] = name == "unrelated" and not segments
        continue
    delta = [a - b for a, b in zip(result["starts"], expected)]
    absolute = sorted(map(abs, delta))
    row["median_ms"] = statistics.median(absolute)
    row["p95_ms"] = absolute[math.ceil(len(delta) * 0.95) - 1]
    ranges = [(0, 11), (12, 23)] if name == "jump" else [(0, 23)]
    row["drift_ms_per_min"] = [
        round((delta[b] - delta[a]) * 60000 / (expected[b] - expected[a]), 6)
        for a, b in ranges]
    row["passed"] = max(absolute) == 0 and len(segments) == len(ranges)
    if name == "jump" and len(segments) == 2:
        row["jump_location_error_ms"] = segments[1]["from_ms"] - case[0][12]["start"]
        row["jump_size_error_ms"] = segments[1]["offset_ms"] - segments[0]["offset_ms"] - 3000
        row["passed"] &= row["jump_location_error_ms"] == row["jump_size_error_ms"] == 0

summary["cases"] = rows
summary["failure_rate"] = sum(not r["passed"] for r in rows.values()) / len(rows)
doc = ["# Synthetic sync v1", "", "Case | Anchors | Median ms | P95 ms | Pass",
       "---|---:|---:|---:|---"]
for name, row in rows.items():
    doc.append(f"{name} | {row['anchors']} | {row.get('median_ms', '—')} | {row.get('p95_ms', '—')} | {row['passed']}")
doc.extend(["", "The unrelated case expects no solution. All other cases require exact starts and the expected segment count. See results.json for drift, jumps, parameters and input digest."])
(root / "results.json").write_text(json.dumps(summary, indent=2, sort_keys=True) + "\n")
(root / "README.md").write_text("\n".join(doc) + "\n")
print("\n".join(doc))
raise SystemExit(int(summary["failure_rate"] != 0))
