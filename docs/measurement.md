# Measurement and qualification

## Compare a CPU package or GPU against an independent meter

Use a dedicated machine. Record the CPU model, power limits, kernel, GPU UUID, driver, model revision and background activity. Give the collector read-only access. Synchronize any accelerator work before the monitored command finishes. A whole-machine wall meter includes unrelated components and cannot isolate CPU or GPU error.

1. Start an independently calibrated meter with synchronized timestamps and the same electrical boundary as the selected counter. Record continuous readings and calibration metadata.
2. Run `python -m dol8.cli agent --local-only --gpu "$GPU_UUID" --json run.json -- python task.py`. Use `--cpu-only` instead of `--gpu` for CPU-only work. Review each device's source and availability reason.
3. Integrate the independent signal for the same window. For each device the Unix timestamps equal the report's UTC start minus `command_offset_s` plus that device's `start_s` or `end_s`. Do not copy the reported device joules into the reference.
4. Export JSON with the same `task_id` and a `readings` array. Each reading must include `device` and `scope` matching the exact device key, independent `meter` name, `calibration_id`, numeric `start_unix_s`, `end_unix_s` and positive `joules`.
5. Run `python -m dol8.cli verify-meter run.json reference.json`. Windows must match within 10 ms. The signed percentage is 100 × (counter − reference) / reference. The tool cannot authenticate an instrument, determine physical boundaries or certify calibration.
6. Repeat idle and loaded tests across durations and publish raw traces, uncertainty and repeatability. Recheck after firmware, hardware or power-policy changes. Keep enforcement off pending qualification.

## Compare reviewed revisions

Run only trusted code on isolated, disposable infrastructure with no deployment secrets. The hosted workflow uses an ephemeral Ubuntu runner with read-only repository access, checks out the exact base and head SHAs in separate directories and disables credential persistence. It skips forks. The first rollout uses the candidate harness if the base lacks one. Later comparisons prefer the base harness.

For a local run, prepare separate clean Git checkouts of the reviewed base and head. From the trusted harness checkout run the following.

```bash
python -m dol8.benchmark /path/to/base /path/to/head --pairs 4 --out paired.json
```

The fixed workload calls each revision's actual Python statistics code 25,000 times per trial on the same recorded request durations. It uses the same interpreter and standard library. There are no target build dependencies. The harness records source SHAs, input and program hashes, one warmup per side, alternating AB/BA pairs, elapsed times, output digests and gross CPU counters. The CPU window includes process startup and shutdown. Results describe this workload only.

Failure or unequal output invalidates the comparison. Missing energy causes a refusal without treating absent readings as zero. A matched result is descriptive and advisory. Use two copies of one revision for A/A trials before testing a change. Determine noise and false alarm rates separately before choosing any blocking policy. Never enable persistent self-hosted execution of arbitrary PR code.

## Monitoring

The read-only dashboard binds to loopback. Run `python -m dol8.cli dashboard --history sessions.sqlite --gpu "$GPU_UUID"` to select a physical GPU. Agent sessions need their own device options. History is opt-in and contains workload labels, timestamps, dataset identifiers and aggregate metrics. Remove the SQLite file after closing the server to clear history. Session JSON and HTML have their own retention.

The live total measures the device since dashboard startup. Each saved row measures a separate command. Comparisons require the same labeled workload, dataset, devices, prompt count and accuracy, plus passing checks. Use a single machine and fixed configuration per history file. Differences are descriptive. No task-level energy attribution is inferred.
