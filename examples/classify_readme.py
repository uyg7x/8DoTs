"""Classify real README lines with SmolLM2. One constrained output token per row."""

import hashlib
import json
import sys
import platform
import time
from pathlib import Path

import numpy as np
import onnxruntime as ort
from tokenizers import Tokenizer

from dol8.usage import request, workload

REVISION = "b8a5c0f183b78c55955a5364f610c36668b5e681"


def verify(path, expected):
    if hashlib.sha256(path.read_bytes()).hexdigest() != expected:
        raise ValueError(f"Unexpected file digest for {path.name}")


def main(folder, variant):
    model = folder / "model_quantized.onnx"
    tokens = folder / "tokenizer.json"
    data = Path(__file__).with_name("readme.json")
    verify(model, "0fab87142e3eb1fcacb881f8282e7473e62ad66920c347b81f088da6fda2da37")
    verify(tokens, "7d27c493c729a66ecefc837280b05d948b1ed50d130eebdbf911b1b36cf38ed7")
    verify(data, "d261000fa6e9724291c8bb2a6515c165df70a47815b1c2e63b8612e063ffa68d")
    workload(
        "README command classification",
        variant,
        hashlib.sha256(data.read_bytes()).hexdigest(),
        f"Python {platform.python_version()}, ONNX Runtime {ort.__version__}, CPU, 1 thread",
    )
    tok = Tokenizer.from_file(str(tokens))
    options = ort.SessionOptions()
    options.intra_op_num_threads = 1
    session = ort.InferenceSession(
        str(model), options, providers=["CPUExecutionProvider"]
    )
    classes = ("Text", "Command") if variant == "category" else ("No", "Yes")
    labels = [tok.encode(s).ids for s in classes]
    assert all(len(label) == 1 for label in labels)
    instructions = {
        "category": "Label the following as Command (terminal input) or Text (ordinary prose). Output only Command or Text.",
        "base": "Is this a shell command? Answer Yes or No.",
        "guided": (
            "Classify the line below. Answer Yes for a command you type into a terminal, "
            "or No for an English sentence.\nLine: ls -la\nAnswer: Yes\n"
            "Line: This guide covers installation.\nAnswer: No\nLine:"
        ),
    }
    for row in json.loads(data.read_text(encoding="utf8")):
        started = time.monotonic()
        prompt = (
            "<|im_start|>user\n"
            + instructions[variant]
            + "\n"
            + row["text"]
            + "<|im_end|>\n<|im_start|>assistant\n"
        )
        ids = np.array([tok.encode(prompt).ids], dtype=np.int64)
        feed = {
            "input_ids": ids,
            "attention_mask": np.ones_like(ids),
            "position_ids": np.arange(ids.size, dtype=np.int64)[None, :],
        }
        for tensor in session.get_inputs():
            if tensor.name.startswith("past_key_values."):
                feed[tensor.name] = np.empty((1, 3, 0, 64), dtype=np.float32)
        logits = session.run(["logits"], feed)[0][0, -1]
        answer = bool(logits[labels[1][0]] > logits[labels[0][0]])
        key = str(row["line"])
        request(
            prompt_id=key,
            attempt_id=key,
            model="SmolLM2-135M-Instruct/quantized@" + REVISION,
            started=started,
            input_tokens=ids.size,
            output_tokens=1,
            correct=answer == row["command"],
        )


if __name__ == "__main__":
    main(Path(sys.argv[1]), sys.argv[2])
