---
name: dol8-energy
description: Measure and compare the energy use of code with the 8DoTs (`dol8` command) CLI. Use when the user asks to check energy, power or efficiency of code, or to prove a new version uses less energy than an old one.
---

# Measure code energy with 8DoTs

Paths below are relative to this skill's folder. Run them from there, or use full paths.
Use `python` instead of `python3` on Windows.

## Steps
1. Check the machine: `python3 scripts/check_energy.py doctor`
2. If it says 8DoTs is missing, tell the user it will download a binary from GitHub.
   After they agree: `python3 scripts/install_dol8.py`
3. Measure one script: `python3 scripts/check_energy.py /path/script.py`
4. Compare two versions: `python3 scripts/check_energy.py /path/old /path/new --entry main.py`

8DoTs really runs the code, many times. Read it first. Ask the user before running code
that writes or deletes files, uses the network, sends messages or costs money.

## Report to the user
- Energy in joules, duration, variation (CoV), tier and confidence.
- For comparisons: the percentage change and the verdict.

## Honesty rules
- Tier D is an estimate. Never call it a hardware measurement.
- Tier E shows 0 J, which means "not measured".
- If `inconclusive` is true, there is NO verdict, even if `gate_action` says pass or the exit code is 0.
- A net result of 0 J usually means the code was too short. Use a bigger input so one run takes 1-2 seconds.
- If the result is advisory, say so. Do not pick a winner.
- Do not use sudo or change system permissions without asking.

See `references/tiers.md` for tiers and `references/commands.md` for more commands.
