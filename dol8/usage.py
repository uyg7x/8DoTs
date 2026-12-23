"""Opt-in, process-local instrumentation. Only usage metadata goes to the collector."""

from __future__ import annotations

import hashlib
import json
import math
import os
import re
import time
from pathlib import Path


def _key(value):
    if not isinstance(value, str) or not value.strip():
        raise ValueError("expected a nonempty identifier")
    return hashlib.sha256(value.encode()).hexdigest()


def _count(value):
    if value is None or (type(value) is int and value >= 0):
        return value
    raise ValueError("token counts must be nonnegative integers or None")


def _evidence(data, attempt):
    """Require explicit request-level evidence, including the reporting window."""
    if data is None:
        return None
    required = ("source", "equipment", "method", "attempt_id")
    if not all(isinstance(data.get(k), str) and data[k].strip() for k in required):
        raise ValueError("incomplete energy attribution")
    if data["attempt_id"] != attempt or data.get("scope") != "request":
        raise ValueError("energy evidence must match the request")
    for key in ("value", "start_unix_s", "end_unix_s"):
        if (
            type(data.get(key)) not in (int, float)
            or not math.isfinite(data[key])
            or data[key] < 0
        ):
            raise ValueError("invalid energy evidence")
    if data["end_unix_s"] <= data["start_unix_s"] or data["value"] == 0:
        raise ValueError("unresolved energy or window")
    factor = {"J": 1, "Wh": 3600, "kWh": 3600000}.get(data.get("unit"))
    if factor is None:
        raise ValueError("unrecognized energy unit")
    return {
        k: data[k]
        for k in ("source", "equipment", "method", "start_unix_s", "end_unix_s")
    } | {"joules": data["value"] * factor}


def _emit(event):
    path = os.environ.get("DOL8_EVENTS")
    if path:
        with Path(path).open("a", encoding="utf-8") as stream:
            stream.write(json.dumps(event, allow_nan=False) + "\n")


def request(
    *,
    prompt_id,
    attempt_id,
    model,
    started,
    provider="local",
    input_tokens=None,
    output_tokens=None,
    cached_tokens=None,
    success=True,
    correct=None,
    energy=None,
):
    """Call once per final response or failed attempt. started uses time.monotonic()."""
    if (
        provider not in ("openai", "local", "anthropic", "gemini")
        or not isinstance(model, str)
        or not model.strip()
    ):
        raise ValueError("invalid provider or model")
    if type(success) is not bool or (correct is not None and type(correct) is not bool):
        raise ValueError("invalid attempt outcome")
    if cached_tokens is not None and (
        input_tokens is None or _count(cached_tokens) > _count(input_tokens)
    ):
        raise ValueError("cached tokens must be a subset of input tokens")
    if provider == "local" and energy is not None:
        raise ValueError("local energy is collected once per session")
    end = time.monotonic()
    if not 0 <= started <= end:
        raise ValueError("invalid start")
    _emit(
        dict(
            kind="request",
            prompt=_key(prompt_id),
            id=_key(attempt_id),
            model=model,
            provider=provider,
            start=started,
            end=end,
            success=success,
            correct=correct,
            input=_count(input_tokens),
            output=_count(output_tokens),
            cached=_count(cached_tokens),
            energy=_evidence(energy, attempt_id),
        )
    )


def openai_response(response, *, prompt_id, started, energy=None):
    """Adapt a final OpenAI Responses API object (or model_dump() dictionary)."""
    if not isinstance(response, dict):
        response = response.model_dump()
    usage = response.get("usage") or {}
    request(
        prompt_id=prompt_id,
        attempt_id=response["id"],
        model=response["model"],
        started=started,
        provider="openai",
        success=response.get("status") == "completed",
        input_tokens=usage.get("input_tokens"),
        output_tokens=usage.get("output_tokens"),
        cached_tokens=(usage.get("input_tokens_details") or {}).get("cached_tokens"),
        energy=energy,
    )


def anthropic_message(message, *, prompt_id, started, energy=None):
    """Final Messages API response. Cache reads and cache writes are disjoint."""
    if not isinstance(message, dict):
        message = message.model_dump()
    usage = message.get("usage") or {}
    counts = [
        usage.get("input_tokens"),
        usage.get("cache_creation_input_tokens", 0),
        usage.get("cache_read_input_tokens", 0),
    ]
    total = None if None in counts else sum(_count(x) for x in counts)
    request(
        prompt_id=prompt_id,
        attempt_id=message["id"],
        model=message["model"],
        provider="anthropic",
        started=started,
        energy=energy,
        success=message.get("stop_reason") in ("end_turn", "stop_sequence", "tool_use"),
        input_tokens=total,
        output_tokens=usage.get("output_tokens"),
        cached_tokens=usage.get("cache_read_input_tokens"),
    )


def gemini_response(response, *, prompt_id, started, energy=None):
    """Final generateContent REST response. Cached tokens are included in promptTokenCount."""
    usage = response.get("usageMetadata") or {}
    candidates = response.get("candidates") or []
    count = usage.get("candidatesTokenCount")
    thoughts = usage.get("thoughtsTokenCount", 0)
    extra = usage.get("toolUsePromptTokenCount", 0)
    inputs = usage.get("promptTokenCount")
    request(
        prompt_id=prompt_id,
        attempt_id=response["responseId"],
        model=response["modelVersion"],
        provider="gemini",
        started=started,
        energy=energy,
        success=bool(candidates)
        and all(c.get("finishReason") == "STOP" for c in candidates),
        input_tokens=(
            None if None in (inputs, extra) else _count(inputs) + _count(extra)
        ),
        output_tokens=(
            None if None in (count, thoughts) else _count(count) + _count(thoughts)
        ),
        cached_tokens=usage.get("cachedContentTokenCount"),
    )


def span(kind, span_id, started):
    if kind not in ("tool", "retrieval", "execution"):
        raise ValueError("unknown span kind")
    _emit(dict(kind=kind, id=_key(span_id), start=started, end=time.monotonic()))


def workload(name, variant, dataset_sha256, runtime):
    """Record public experiment metadata without filenames or model inputs."""
    _emit(
        dict(
            kind="workload",
            name=name,
            variant=variant,
            dataset_sha256=dataset_sha256,
            runtime=runtime,
        )
    )


def collect(path, start, end):
    try:
        return _parse(path, start, end)
    except (AttributeError, KeyError, TypeError, OverflowError) as error:
        raise ValueError("invalid event record") from error


def _parse(path, start, end):
    """Whitelist fields, normalize timestamps and reject conflicting duplicate IDs."""
    attempts = {}
    metadata = None
    for line in path.read_text(encoding="utf-8").splitlines():
        raw = json.loads(line)
        if raw["kind"] == "workload":
            if metadata is not None or not re.fullmatch(
                "[a-f0-9]{64}", raw["dataset_sha256"]
            ):
                raise ValueError("invalid workload manifest")
            metadata = {
                k: raw[k] for k in ("name", "variant", "dataset_sha256", "runtime")
            }
            if not all(isinstance(v, str) and v.strip() for v in metadata.values()):
                raise ValueError("invalid experiment labels")
            continue
        if not re.fullmatch("[a-f0-9]{64}", raw["id"]):
            raise ValueError("invalid event ID")
        event = {key: raw[key] for key in ("kind", "id", "start", "end")}
        if not start <= event["start"] <= event["end"] <= end:
            raise ValueError("event outside session")
        if event["kind"] == "request":
            for key in (
                "prompt",
                "model",
                "provider",
                "success",
                "correct",
                "input",
                "output",
                "cached",
                "energy",
            ):
                event[key] = raw[key]
            if (
                event["provider"] not in ("openai", "local", "anthropic", "gemini")
                or type(event["success"]) is not bool
                or (event["correct"] is not None and type(event["correct"]) is not bool)
                or not re.fullmatch("[a-f0-9]{64}", event["prompt"])
                or not isinstance(event["model"], str)
            ):
                raise ValueError("invalid request metadata")
            if event["energy"] is not None:
                if event["provider"] == "local":
                    raise ValueError("duplicate local energy")
                d = event["energy"]
                event["energy"] = _evidence(
                    dict(
                        d,
                        value=d["joules"],
                        unit="J",
                        attempt_id=event["id"],
                        scope="request",
                    ),
                    event["id"],
                )
            for key in ("input", "output", "cached"):
                _count(event[key])
        elif event["kind"] not in ("tool", "retrieval", "execution"):
            raise ValueError("unknown event")
        key = (event["kind"], event.get("provider"), event["id"])
        if key in attempts:
            if any(
                value != attempts[key][k]
                for k, value in event.items()
                if k not in ("start", "end")
            ):
                raise ValueError("conflicting attempt records")
            continue
        event["start"] -= start
        event["end"] -= start
        attempts[key] = event
    return list(attempts.values()), metadata
