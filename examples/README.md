# AI agent reporting and a local inference check

Run from the repository root with Python 3.12. The reporter works from source with no model download. The example below needs the pinned model and libraries. Use the Python source checkout or the 0.10.0 Rust bridge with a matching installed wheel.

## Reproduce the classification test

The task classifies 12 real lines from [README at 7bde83d](https://github.com/uyg7x/8DoTs/blob/7bde83d738963437af7271f9b52b42a4d0999839/README.md) as commands or prose. [Inputs and labels](readme.json) include the original line numbers. No line is executed. The script verifies SHA-256 digests of the data, tokenizer and model before inference.

```bash
python -m pip install numpy==2.3.5 onnxruntime==1.32.0 tokenizers==0.22.2
model_dir=$(mktemp -d)
base=https://huggingface.co/onnx-community/SmolLM2-135M-Instruct-ONNX/resolve/b8a5c0f183b78c55955a5364f610c36668b5e681
curl -fLsS "$base/tokenizer.json" -o "$model_dir/tokenizer.json"
curl -fLsS "$base/onnx/model_quantized.onnx" -o "$model_dir/model_quantized.onnx"
python -m dol8.cli agent --cpu-only --local-only --expected-prompts 12 \
  --min-accuracy 0.75 --max-seconds 30 --json session.json --html session.html \
  -- python -m examples.classify_readme "$model_dir" base
```

The check requires at least 9 correct answers from 12 prompts in 30 seconds. These are demonstration criteria. Replace `base` with `guided` or `category` to repeat the other runs. The first two use a constrained Yes/No decision. The third changes the prompt and label vocabulary to Command/Text. Each decision selects the higher of two next-token logits. Those three variants produce one output token per row. Each cold session includes interpreter startup, file verification, model loading and inference. Requests run sequentially with batch size one and one ONNX intra-op thread.

| Local trace | Input tokens | Output tokens | Correct | Quality gate | Energy |
| --- | ---: | ---: | ---: | --- | --- |
| [Base](results/base.json) | 803 | 12 | 6/12 | FAIL | Unknown |
| [Guided](results/guided.json) | 1,259 | 12 | 6/12 | FAIL | Unknown |
| [Category](results/category.json) | 923 | 12 | 6/12 | FAIL | Unknown |

These runs used Linux x86-64 on a virtualized AMD EPYC 9V74 host with a two-CPU quota. The workload exited normally. The quality gate returned **1** for all three. Review the classifier before optimizing it. This tiny set measures integration behavior only. The host exposed no CPU package counters. There was no GPU or cloud inference in this task. No energy comparison or efficiency claim follows from these timings.

## Additional 0.10.0 experiments

Keep the input file, model revision, 75% minimum and 30-second deadline fixed. Substitute the variant in the command above. The table includes each completed experiment. These runs reuse the development set, so the best score needs independent replication.

| Variant | Correct | Quality gate | Method |
| --- | ---: | --- | --- |
| [fewshot](results/fewshot.json) | 8/12 | FAIL | Completion with separate prose and command examples |
| [language](results/language.json) | 8/12 | FAIL | English versus shell labels |
| [format](results/format.json) | 7/12 | FAIL | Text versus code labels |
| [likelihood](results/likelihood.json) | 8/12 | FAIL | Compare line likelihood under two prefixes |
| [centroid](results/centroid.json) | 9/12 | PASS | Classify normalized final logits by nearest class centroid |

The centroid variant learns two centers from 16 separate lines in [CONTRIBUTING.md](../CONTRIBUTING.md) with fixed line numbers and a verified digest. The frozen ONNX model produces the features. The 12 scored README prompts contribute 633 input tokens. Training is inside the session window and excluded from scored-prompt token counts. Likelihood and centroid use no generated tokens. Avoid comparing their token totals directly with generation runs. No hardware readings were available.

## Instrument a real agent


Run `python -m dol8.cli agent --html session.html --json session.json -- python your_agent.py`. Make the source package importable by the child, for example with `PYTHONPATH="$PWD"` on Linux. An uninstrumented program still gets elapsed time and available counters. Prompt and token counts stay unknown.

For an OpenAI Responses client, call the adapter on the final response once per attempt. The caller supplies the client, model, input and logical prompt ID.

```python
import time
from dol8.usage import openai_response

started = time.monotonic()
response = client.responses.create(model=model, input=message)
openai_response(response, prompt_id=prompt_id, started=started)
```

The following adapters consume final response objects. They make no network calls. Use the same keyword arguments as the OpenAI example.

| API | Adapter | Token handling |
| --- | --- | --- |
| [OpenAI Responses](https://platform.openai.com/docs/api-reference/responses/object) | `openai_response` | Cached input is a subset of input. |
| [Anthropic Messages](https://docs.anthropic.com/en/api/messages) | `anthropic_message` | Add cache writes and reads to uncached input. |
| [Gemini generateContent](https://ai.google.dev/api/generate-content#UsageMetadata) | `gemini_response` | Pass the REST JSON. Include tool prompt and thought counts where supplied. |

Use a stable opaque prompt ID across retries. Response IDs identify attempts. Repeated final events are counted once. Use `dol8.usage.request` for local inference or failed attempts without a response, with a fresh attempt ID and `success=False` on failure. SDK retries invisible to the caller require separate instrumentation. Missing counts propagate to totals. Cached input tokens are already included in input. `span(kind, span_id, started)` records tool, retrieval or execution windows. Overlapping spans never add device energy.

- **CPU** reads gross Linux powercap package energy only. Allow read access to the relevant counters. The sampler checks every 100 ms, refuses decreases and rejects intervals long enough for a wrap under an assumed 2,000 W per-package upper bound. This is an operational assumption, pending validation.
- **GPU** requires `nvidia-ml-py` and cumulative NVML energy support. Repeat `--gpu GPU-...` with each full physical UUID from `nvidia-smi -L`. If NVML explicitly lacks a cumulative counter, the source checkout can integrate power readings into advisory `sampled_j`. Sampling gaps over 0.5 seconds invalidate the estimate. Lost counters stay unknown. Samples never enter totals. The caller must select the correct devices and synchronize work before exit. The tool does not attribute shared counters to a process or infer joules from a power snapshot.
- **Scope** defaults to CPU, GPU and remote inference. Use `--cpu-only` to exclude GPU and `--local-only` to exclude remote inference. Totals and 10 W LED equivalents require all declared components. Local totals exclude peripherals, PSU losses and other equipment. Any combined value with remote energy includes estimates.
- **Provider energy** is normally unavailable. Pass optional `energy` to the adapter only for documented per-request attribution. Required fields are `scope` equal to `request`, matching `attempt_id`, `value`, `unit` (J, Wh or kWh), `start_unix_s`, `end_unix_s`, `source`, `equipment` and `method`. The caller is responsible for verifying provider evidence. Billing and tokens alone give no server joules.
- **Optional estimates** use `--factors file.json` with `region`, `effective_date` (YYYY-MM-DD), HTTPS `source_url`, and either `price_per_kwh` with `currency` or `grams_co2e_per_kwh` or both. The estimates apply only to local measured electricity, excluding provider charges and lifecycle emissions.
- **Privacy** uses a temporary local event file removed at session end. Child output is suppressed. Run the command directly to debug it. Remove exported HTML, JSON, Chrome traces and any saved history separately. See [retention controls](../docs/measurement.md#monitoring-and-retention). Identifiers are hashed, not anonymous. Use opaque IDs and public metadata. Review model, evidence and factor fields before sharing. The child is trusted to report accurate usage.
- **CI** returns 2 for child failure or timeout, 130 for interruption and 1 for failed quality checks or invalid configuration. A timing-only request without instrumented calls fails. A successful time or count check without a minimum accuracy reports quality as UNASSESSED. A successful process can return 0 with unknown energy. Keep energy enforcement off until a dedicated runner and workload have been qualified.
