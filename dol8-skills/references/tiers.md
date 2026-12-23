# Measurement tiers
| Tier | Source | Meaning |
|---|---|---|
| A | Linux RAPL, macOS powermetrics, Windows Intel PCM | Hardware-backed (validation still pending, per project docs) |
| D | CPU use x TDP estimate, or perf | Estimate only |
| E | Wall time | Reports 0 J, not measured |

Virtual machines, WSL2 and most cloud runners hide hardware counters.
Do not compare results from different tiers.
