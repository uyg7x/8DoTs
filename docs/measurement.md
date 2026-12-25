# Measurement and qualification

## Compare a CPU package or GPU against an independent meter

Use a dedicated machine. Record the CPU model, power limits, kernel, GPU UUID, driver, model revision and background activity. Give the collector read-only access. Synchronize any accelerator work before the monitored command finishes. A whole-machine wall meter includes unrelated components and cannot isolate CPU or GPU error.

1. Start an independently calibrated meter with synchronized timestamps and the same electrical boundary as the selected counter. Record continuous readings and calibration metadata.
2. Run `python -m dol8.cli agent --local-only --gpu "$GPU_UUID" --json run.json -- python task.py`. Use `--cpu-only` instead of `--gpu` for CPU-only work. Review each device's source and availability reason.
3. Integrate the independent signal for the same window. For each device the Unix timestamps equal the report's UTC start minus `command_offset_s` plus that device's `start_s` or `end_s`. Do not copy the reported device joules into the reference.
4. Export JSON with the same `task_id` and a `readings` array. Each reading must include `device` and `scope` matching the exact device key, independent `meter` name, `calibration_id`, numeric `start_unix_s`, `end_unix_s` and positive `joules`.
5. Run `python -m dol8.cli verify-meter run.json reference.json`. Windows must match within 10 ms. The signed percentage is 100 × (counter − reference) / reference. The tool cannot authenticate an instrument, determine physical boundaries or certify calibration.
6. Repeat idle and loaded tests across durations and publish raw traces, uncertainty and repeatability. Recheck after firmware, hardware or power-policy changes. Keep enforcement off pending qualification.

## Hosted statistics smoke test

Run only trusted code on isolated, disposable infrastructure with no deployment secrets. The hosted workflow uses an ephemeral Ubuntu runner with read-only repository access, checks out the exact base and head SHAs in separate directories and disables credential persistence. It skips forks. Only the base harness runs. If it is missing, the job fails. This workflow checks statistics code and cannot qualify local inference.

For a local run, prepare separate clean Git checkouts of the reviewed base and head. From the trusted harness checkout run the following.

```bash
python -m dol8.benchmark /path/to/base /path/to/head --pairs 4 --out paired.json
```

The fixed workload calls each revision's actual Python statistics code 25,000 times per trial on the same recorded request durations. It uses the same interpreter and standard library. There are no target build dependencies. The harness records source SHAs, input and program hashes, one warmup per side, alternating AB/BA pairs, elapsed times, output digests and gross CPU counters. The CPU window includes process startup and shutdown. Results describe this workload only.

Failure or unequal output invalidates the comparison. Missing energy causes a refusal without treating absent readings as zero. A matched result is descriptive and advisory. Use two copies of one revision for A/A trials before testing a change. Determine noise and false alarm rates separately before choosing any blocking policy. Never enable persistent self-hosted execution of arbitrary PR code.

## Scored local inference on Linux

Run `qualify-ai` manually from a clean, reviewed source checkout. The collector reads the two committed classifier scripts with Git and runs them as Python code. **Review both full commit IDs before execution.** A commit hash identifies code and does not establish its safety. The classifier reports its own answers. Run as an unprivileged user on an isolated, disposable host without secrets or other workloads. Give the collector read-only access to package counters. Keep the harness and model read-only. Disconnect the network after staging the dependencies, model and Git objects.

Follow the [pinned Python 3.12 setup](../examples/README.md#reproduce-the-classification-test) through both downloads. Keep `model_dir` set in the same shell. Record the machine identity, firmware, temperature, power policy and harness revision. Fix affinity and boost settings for all trials. Use a full clone that contains both commits.

```bash
git rev-parse HEAD
old=ee80d10ed5253640253ec1e531bea17aed6603b9
current=af835fce83d17dc5848ad2fb132cf92c7976a99d

# A/A repeatability check
python -m dol8.cli qualify-ai --repo . --model-dir "$model_dir" \
  --base "$current" --candidate "$current" --pairs 2 --out aa.json

# A/B negative control with different classifier strategies
python -m dol8.cli qualify-ai --repo . --model-dir "$model_dir" \
  --base "$old" --base-variant base --candidate "$current" --pairs 2 --out ab.json
```

The review baseline `7bde83d` supplies the README lines. It predates the classifier. The A/B example deliberately changes quality to test refusal. For an optimization experiment, use the two reviewed implementation SHAs and the same variant on both sides.

Each run uses fixed model, tokenizer, data and training file hashes. A warmup per side precedes alternating AB and BA pairs. Each invocation must finish within 30 seconds, report exactly the 12 expected prompts and score at least 9/12. Each prompt must have the same correctness on both sides, even when aggregate scores match. The collector checks Linux CPU topology, package limits, frequency driver and policy, kernel, runtime, model identity and counter windows. It checks policy before and after each invocation. Keep other settings constant and record them separately.

Read `decision.verdict` in the new `dol8.qualification/1` file. Exit zero means the experiment was recorded. A missing package, failed warmup, different score pattern or missing policy prevents a comparison. `REFUSED` has reasons and no energy delta. `ADVISORY` reports each paired change as 100 × (candidate / base − 1) and the median across pairs, excluding warmups. Energy is gross package energy over the session, including process startup. No idle adjustment is applied to agent sessions. The separate script profiler keeps gross and idle-adjusted values in schema 2.

Save the raw trials, hashes and environment metadata. Each trial contains its agent report when available. Inspect records for device and workload identifiers before sharing. Use a new output path for each experiment. Two pairs exercise the protocol and cannot establish an error rate.

### Coverage and validation status

| Environment | Evidence collected | Remaining validation |
| --- | --- | --- |
| Linux x86-64 VM, AMD EPYC 9V74, Python 3.12, ONNX CPU | Real local inference. A/A scored 9/12 on each invocation. A/B scored 6/12 and 9/12. Both comparisons refused. | No RAPL or frequency policy exposed. No energy measurement. |
| Simulated Linux powercap and NVML | Tests cover incomplete packages, resets, ambiguous wraps, UUID selection and power sampling gaps. | Software behavior only. |
| Dedicated multi-package Linux host | Pending | Check coverage against topology and compare each counter with an independent instrument. |
| Physical NVIDIA GPU | Pending | Record UUID and driver. Verify cumulative readings and power fallback against matched reference windows. |

Timed CPU reads reject decreases and gaps capable of hiding a full counter wrap at an assumed upper bound of 2,000 W per package. Confirm that bound for the target hardware. Resets that recover past the previous value between observations may escape detection. GPU power samples are advisory and never contribute to a measured total. The paired inference protocol is CPU-only.

Before publishing an efficiency result, have another operator repeat the run on a clean, matched host and validate meter agreement as described above. Predefine the change threshold, sample size and acceptable error rates. Measure false alarms on repeated A/A experiments and misses on independently verified, quality-matched A/B changes. Report refusals separately, retain the raw records and repeat after hardware, software or policy changes. Energy blocking stays disabled.

## Monitoring and retention

Run `python -m dol8.cli dashboard --history sessions.sqlite` on loopback. Add `--gpu "$GPU_UUID"` to monitor a physical GPU. Agent sessions need their own device options. Live readings cover the time since startup. History shows the coverage and reasons for missing readings for each command. The dashboard compares timing for matching sessions. It leaves energy differences to the paired protocol.

Add `--trace spans.json` to an agent command to export Chrome trace events. Overlapping spans use separate tracks. Retry attempts retain their own durations. Token counts, provider and timing can still be sensitive. Provider usage alone cannot establish remote energy.

History is opt-in. Use the top-level `task_id` in the agent JSON with `python -m dol8.cli forget-session --history sessions.sqlite TASK_ID` to delete one summary. Close the dashboard before removing the entire database. Delete any exported JSON, HTML, trace files, experiment archives and backups separately.
