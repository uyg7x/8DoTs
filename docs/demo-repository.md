# Demo repository: make an energy check fail on a pull request

This guide shows how to build a small GitHub template repository that demonstrates a real energy regression with identical program output. The repository contains two copies of the same workload:

- `tests/baseline/old_project/main.py` - the efficient reference version.
- `tests/baseline/new_project/main.py` - starts identical on `main`, then a prepared branch/pull request replaces it with a wasteful version that prints the exact same JSON but uses roughly twice the energy.

The pull request runs an 8DoTs energy check with `dol8 compare-folders`. Because both folders are measured in the same job, the demo does not depend on a cached baseline or a particular machine class, and a fork works immediately.

## 1. Create the template repository

Start from a clean local repository:

```sh
git init dol8-energy-demo
cd dol8-energy-demo
mkdir -p tests/baseline/old_project tests/baseline/new_project .github/workflows
```

Copy the fixtures from this 8DoTs checkout. On `main`, both folders start with the efficient implementation so the check passes:

```sh
# Adjust the path to your 8DoTs checkout.
DOL8_SRC=/path/to/8DoTs

cp "$DOL8_SRC/tests/baseline/old_project/main.py" tests/baseline/old_project/main.py
cp "$DOL8_SRC/tests/baseline/old_project/main.py" tests/baseline/new_project/main.py
```

You can also copy the file contents directly from
[`tests/baseline/old_project/main.py`](../tests/baseline/old_project/main.py). The fixtures are pure Python standard-library code and take about a second per run.

Add `.github/workflows/energy.yml`:

```yaml
name: energy gate

on:
  pull_request:
  push:
    branches: [main]
  workflow_dispatch:

permissions:
  contents: read

jobs:
  energy:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: actions/setup-python@v5
        with:
          python-version: "3.12"

      - name: Install 8DoTs
        run: |
          curl -fsSL https://raw.githubusercontent.com/uyg7x/8DoTs/main/install.sh -o /tmp/dol8-install.sh
          sh /tmp/dol8-install.sh
          echo "$HOME/.local/bin" >> "$GITHUB_PATH"

      - name: Compare old and new workloads
        run: |
          dol8 compare-folders \
            tests/baseline/old_project \
            tests/baseline/new_project \
            --entry main.py \
            --runs 5 \
            --threshold 25 \
            --min-confidence LOW \
            --timeout 60 \
            --json dol8-compare.json

      - name: Upload comparison result
        if: always()
        uses: actions/upload-artifact@v4
        with:
          name: dol8-compare
          path: dol8-compare.json
```

The fixtures print the same JSON and checksum, so the workload is fair; the only difference is energy. The threshold is 25% because the wasteful fixture is roughly 2x. `--min-confidence LOW` is used only for this synthetic demo because GitHub-hosted Ubuntu runners are virtual machines with Tier D estimates. For a real project, use a stable self-hosted runner, keep the stronger default confidence floor, and pick a threshold based on measured noise.

Commit and push `main`, then enable template mode in the repository settings (**Settings -> General -> Template repository**). Confirm the `energy gate` workflow passes on `main` before preparing the pull request.

## 2. Prepare the pull request that switches to the wasteful version

Create a branch from `main` and copy this repository's wasteful fixture over `tests/baseline/new_project/main.py`:

```sh
git switch -c demo/wasteful-new-project
cp "$DOL8_SRC/tests/baseline/new_project/main.py" tests/baseline/new_project/main.py
git add tests/baseline/new_project/main.py
git commit -m "Demo: switch new_project to the wasteful version"
git push -u origin demo/wasteful-new-project
```

Open a pull request in the template repository from `demo/wasteful-new-project` to `main` with a title such as **"Demo: same output, about twice the energy"**. You can leave it open as the prepared pull request, or close it and keep the branch; either way the branch is what a fork needs.

The wasteful fixture deliberately repeats passes, repeats sorting/mean work, and round-trips values through strings, while preserving the exact output. On GitHub, the pull request check already shows the `energy` job failing with a regression verdict.

## 3. Fork it and open the prepared pull request

1. On the template repository page, click **Fork** and create the fork under your own account. A fork copies the `main` branch and the `demo/wasteful-new-project` branch.
2. In your fork, open **Pull requests -> New pull request**. Set **base** to your fork's `main` branch and **compare** to `demo/wasteful-new-project`.
   - If the fork page shows a **Compare & pull request** banner for `demo/wasteful-new-project`, you can use that button.
   - If you created a new repository with **Use this template** instead of forking, branches are not copied. Create a branch in your new repository, replace `tests/baseline/new_project/main.py` with the wasteful version above, and open the pull request from that branch.
3. Create the pull request and wait for the `energy gate` workflow to finish. If workflows are disabled on your fork, enable them from the **Actions** tab first.
4. The `energy` job fails. Open its **Compare old and new workloads** step and the uploaded `dol8-compare.json` artifact to see the verdict.

The job log includes a verdict close to:

```text
"delta_pct": ~99
"gate_action": "fail"
"reason": "regression +...% exceeds threshold 25.00%"
Error: Process completed with exit code 1.
```

The pull request check turns red, demonstrating the same kind of failed energy gate you get for a real regression.

## 4. Run the check locally before pushing

From the repository with 8DoTs installed:

```sh
# On main (both folders efficient) - passes.
dol8 compare-folders tests/baseline/old_project tests/baseline/new_project \
  --entry main.py --runs 5 --threshold 25

# After replacing new_project with the wasteful version - exits 1.
dol8 compare-folders tests/baseline/old_project tests/baseline/new_project \
  --entry main.py --runs 5 --threshold 25 --min-confidence LOW --json dol8-compare.json
```

The existing fixture guard in this repository (`tests/test_baseline_fixtures.py`) checks that the two fixtures produce identical output and that the wasteful one is measurably slower, so the demo cannot silently diverge.

## Notes

- This demo compares two folders in the same job with `dol8 compare-folders`. If you want to demonstrate the composite GitHub Action (`action.yml`) instead, see [`examples/dol8-action.yml`](../examples/dol8-action.yml). The Action gates one target against a cached baseline, so a repository must first run on its default branch to save a baseline in that repository's cache; forks do not inherit Actions caches. For that reason, the folder-comparison workflow is the reliable fork-and-PR demo.
- GitHub-hosted runners are shared virtual machines, so numbers are estimates and can vary. The demo uses a large synthetic regression (about 2x) and a 25% threshold so the failure is stable; it is a teaching example, not a performance benchmark.
