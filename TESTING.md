# 8DoTs Hardware Verification Checklist

A 10-minute checklist to confirm 8DoTs measures what it claims on your
machine. It does not replace the physical-meter study in
[`CALIBRATION.md`](CALIBRATION.md); it verifies the backends are reachable and
behave sanely.

## 1. Automated suites (any OS, no hardware needed)

```bash
python -m pytest -q          # Python tests (mocked)
cargo test --workspace       # Rust core + CLI tests
```

Both suites use fake counters and fixtures and must pass on a laptop in a VM.

## 2. Environment check

```bash
dol8 doctor
```

- **PASS** on `energy backend` means a Tier A source or a clearly labeled
  estimate backend was selected; `doctor` prints tier name and source.
- If `energy backend` is FAIL, run `dol8 doctor --fix` to see and
  (with confirmation) apply the suggested fix:
  - Linux bare metal: installs `99-dol8.rules` and adds you to the
    `powercap` group (log out/in afterwards).
  - macOS: adds a validated `/etc/sudoers.d/dol8` entry for
    `/usr/bin/powermetrics`.
  - Windows: prints manual Intel PCM instructions (the tool never installs
    drivers for you).
- VMs/containers: Tier D estimate is the honest maximum; use a bare-metal
  machine for Tier A.

## 3. Sanity run

```bash
dol8 run tests/baseline/old_project/main.py --runs 5 --json result.json
```

- The banner names the tier and source; estimates are labeled as estimates.
- `cov_pct` should be below 10% on an idle machine; if it is higher, close
  background apps and re-run. `--target-cov 5 --max-runs 20` can extend runs
  automatically.
- Compare two versions and check the verdict payload:

```bash
dol8 compare-folders tests/baseline/old_project tests/baseline/new_project \
  --entry main.py --runs 5 --threshold 5 --json compare.json
```

`compare.json` includes `effect_size` (Cohen's d) and `delta_ci95`
(`low`/`high`) alongside the verdict. If you used `--target-cov`, it also sets
`ci_nominal: true` because the interval is not adjusted for optional stopping
(and `--runs` must be at least 3). On a VM the verdict must be
`advisory`/`refuse`, never a hard `fail` from a proxy tier.

## 4. Gate smoke test

```bash
dol8 gate save result.json --out baseline.json
dol8 run tests/baseline/old_project/main.py --runs 5 \
  --gate-baseline baseline.json --threshold 5
```

Exit codes: `0` pass, `1` regression beyond threshold, `2` error,
`3` refused (cross-tier / invalid). A refusal or inconclusive result is a
correct answer when noise or tier mismatch prevents proof.

## 5. Report a failure

Include OS, CPU, `dol8 doctor` output, the raw JSON, and the command you ran.
Hardware validation status is tracked in the README; physical-meter results
belong in `CALIBRATION.md` with raw traces attached.
