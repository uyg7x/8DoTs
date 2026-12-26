# Direct 8DoTs commands (binary v0.9.1)
- `dol8 doctor`
- `dol8 run script.py --runs 10 --warmup 1 --json results.json`
- `dol8 compare-folders old/ new/ --entry main.py --runs 10 --threshold 5`
- `dol8 gate save results.json --out baseline.json`
- `dol8 run script.py --gate-baseline baseline.json --threshold 5`

The pip package has a different CLI (`compare`, not `compare-folders`). This skill uses the binary.
