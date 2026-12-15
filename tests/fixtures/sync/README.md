# Synthetic sync v1

Case | Anchors | Median ms | P95 ms | Pass
---|---:|---:|---:|---
shift | 24 | 0.0 | 0 | True
drift | 24 | 0.0 | 0 | True
jump | 24 | 0.0 | 0 | True
deletion | 20 | 0.0 | 0 | True
repetition | 24 | 0.0 | 0 | True
unrelated | 0 | — | — | True

The unrelated case expects no solution. All other cases require exact starts and the expected segment count. See results.json for drift, jumps, parameters and input digest.
