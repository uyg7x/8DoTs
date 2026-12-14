from __future__ import annotations

import json
import math
import random
import statistics
from dataclasses import dataclass

SEED = 42
NUM_RECORDS = 600_000  # tune this to control runtime (~0.5-1s per run)


@dataclass(frozen=True)
class Sample:
    index: int
    value: float


def generate_samples(n: int) -> list[Sample]:
    rng = random.Random(SEED)
    return [Sample(i, rng.random() * 100.0) for i in range(n)]


def normalize(samples: list[Sample]) -> list[float]:
    """Single pass over the data. Mean computed once, reused everywhere."""
    mean = math.fsum(s.value for s in samples) / len(samples)
    return [abs(s.value - mean) for s in samples]


def summarize(deviations: list[float]) -> dict:
    ordered = sorted(deviations)
    return {
        "count": len(deviations),
        "mean": statistics.fmean(deviations),
        "stdev": statistics.pstdev(deviations),
        "p95": ordered[int(0.95 * len(ordered))],
        "checksum": int(math.fsum(deviations) * 1000) % 1_000_003,
    }


def main() -> None:
    samples = generate_samples(NUM_RECORDS)
    deviations = normalize(samples)
    print(json.dumps(summarize(deviations), indent=2))


if __name__ == "__main__":
    main()