"""Classify README lines with frozen SmolLM2 features or constrained predictions."""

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


def predict(session, ids):
    feed = {
        "input_ids": ids,
        "attention_mask": np.ones_like(ids),
        "position_ids": np.arange(ids.size, dtype=np.int64)[None, :],
    }
    for tensor in session.get_inputs():
        if tensor.name.startswith("past_key_values."):
            feed[tensor.name] = np.empty((1, 3, 0, 64), dtype=np.float32)
    return session.run(["logits"], feed)[0]


def log_likelihood(session, tok, prefix, text):
    """Mean next-token log probability of the line, conditioned on a class."""
    lead = tok.encode(prefix).ids
    line = tok.encode(text).ids
    seq = lead + line
    logits = predict(session, np.array([seq], dtype=np.int64))[
        0, len(lead) - 1 : -1
    ].astype(np.float64)
    logits -= logits.max(axis=1, keepdims=True)
    score = logits[np.arange(len(line)), line] - np.log(np.exp(logits).sum(axis=1))
    return score.mean(), len(seq)


def embedding(session, tok, text):
    ids = np.array([tok.encode("Snippet: " + text + "\nType:").ids], dtype=np.int64)
    features = predict(session, ids)[0, -1].astype(np.float64)
    features -= features.mean()
    return features / np.linalg.norm(features), ids.size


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
    if variant == "centroid":
        # Learn a nearest-centroid classifier on frozen model features.
        # Only CONTRIBUTING lines are used for fitting. README labels are held out.
        training = data.parent.parent / "CONTRIBUTING.md"
        verify(
            training, "48f6e43caa24e433de150eb0a2a517aaf90bb4d11c58a72ab536bf6755bb79f2"
        )
        lines = training.read_text(encoding="utf8").splitlines()
        groups = ((3, 4, 7, 8, 12, 34, 36, 40), (18, 19, 24, 25, 30, 38, 47, 53))
        centers = []
        for group in groups:
            features = [embedding(session, tok, lines[i - 1].strip())[0] for i in group]
            center = np.mean(features, axis=0)
            centers.append(center / np.linalg.norm(center))
    classes = ("Text", "Command") if variant == "category" else ("No", "Yes")
    if variant == "fewshot":
        classes = (" prose", " command")
    if variant == "language":
        classes = (" English", " shell")
    if variant == "format":
        classes = (" text", " code")
    labels = [tok.encode(s).ids for s in classes]
    assert all(len(label) == 1 for label in labels)
    instructions = {
        "fewshot": "",
        "language": "",
        "format": "",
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
        if variant == "centroid":
            feature, count = embedding(session, tok, row["text"])
            answer = int(np.argmax(np.dot(centers, feature)))
            key = str(row["line"])
            request(
                prompt_id=key,
                attempt_id=key,
                model="SmolLM2-135M-Instruct/quantized+centroid@" + REVISION,
                started=started,
                input_tokens=count,
                output_tokens=0,
                correct=answer == row["command"],
            )
            continue
        if variant == "likelihood":
            prose, a = log_likelihood(
                session,
                tok,
                "Here is a paragraph in English from the documentation:\n",
                row["text"],
            )
            shell, b = log_likelihood(
                session,
                tok,
                "Run the following shell command in a terminal:\n```bash\n",
                row["text"],
            )
            key = str(row["line"])
            request(
                prompt_id=key,
                attempt_id=key,
                model="SmolLM2-135M-Instruct/quantized@" + REVISION,
                started=started,
                input_tokens=a + b,
                output_tokens=0,
                correct=bool(shell > prose) == row["command"],
            )
            continue
        prompt = (
            "<|im_start|>user\n"
            + instructions[variant]
            + "\n"
            + row["text"]
            + "<|im_end|>\n<|im_start|>assistant\n"
        )
        if variant == "fewshot":
            # Plain completion with independent examples. The model sees no test labels.
            prompt = (
                "Classify each line as prose or command.\n"
                "Line: cargo build --release\nType: command\n"
                "Line: This program runs on Linux.\nType: prose\n"
                "Line: python -m unittest discover\nType: command\n"
                "Line: Download the matching installer for your computer.\nType: prose\n"
                "Line: git status --short\nType: command\n"
                "Line: The display shows elapsed time in seconds.\nType: prose\n"
                f"Line: {row['text']}\nType:"
            )
        if variant == "language":
            prompt = (
                "Classify each snippet by language: English or shell.\n"
                "Snippet: See the installation instructions for details.\nLanguage: English\n"
                "Snippet: cargo build --release\nLanguage: shell\n"
                "Snippet: Please check your system requirements.\nLanguage: English\n"
                "Snippet: git status --short\nLanguage: shell\n"
                f"Snippet: {row['text']}\nLanguage:"
            )
        if variant == "format":
            prompt = (
                "Which format is appropriate for the following snippet?\n"
                "Snippet: Run this command in a terminal.\nFormat: text\n"
                "Snippet: python --version\nFormat: code\n"
                "Snippet: To continue, open your editor and create a file.\nFormat: text\n"
                "Snippet: cargo test --workspace\nFormat: code\n"
                "Snippet: The software is available on macOS.\nFormat: text\n"
                f"Snippet: {row['text']}\nFormat:"
            )
        ids = np.array([tok.encode(prompt).ids], dtype=np.int64)
        logits = predict(session, ids)[0, -1]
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
