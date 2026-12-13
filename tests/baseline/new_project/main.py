from __future__ import annotations

import json
import math
import random
import statistics
from dataclasses import dataclass

SEED = 42
NUM_RECORDS = 600_000  # MUST match old_project so the comparison is honest


@dataclass(frozen=True)
class Sample:
    index: int
    value: float


def generate_samples(n: int) -> list[Sample]:
    rng = random.Random(SEED)
    samples = []
    for i in range(n):
        # INEFFICIENT: string round-trip per record instead of using the float
        # directly (pure energy burn). repr() round-trips losslessly, so the
        # value is bit-identical to old_project's.
        label = "sample-" + str(i) + "-" + repr(rng.random() * 100.0)
        samples.append(Sample(i, float(label.rsplit("-", 1)[1])))
    return samples


def normalize(samples: list[Sample]) -> list[float]:
    # INEFFICIENT: the mean is computed twice (second use discarded), and the
    # deviations are built over two full passes where one would do. Python
    # does no dead-code elimination, so the wasted passes genuinely burn
    # energy - this is what makes the fixture ~2x. The arithmetic per item is
    # bit-identical to old_project so the guard's checksum test passes.
    mean = math.fsum(s.value for s in samples) / len(samples)
    mean = math.fsum(s.value for s in samples) / len(samples)  # wasted repeat

    deviations = []
    for s in samples:
        d = abs(s.value - mean)
        deviations.append(d)

    for i, s in enumerate(samples):  # second full pass, same computation
        d = abs(s.value - mean)
        deviations[i] = max(deviations[i], d)

    return deviations


def summarize(deviations: list[float]) -> dict:
    report = []
    # INEFFICIENT: builds report via list concatenation, plus an extra
    # full sort whose result is thrown away.
    report += [("count", len(deviations))]
    report += [("mean", statistics.fmean(deviations))]
    report += [("stdev", statistics.pstdev(deviations))]
    report += [("p95", sorted(deviations)[int(0.95 * len(deviations))])]
    _discarded = sorted(deviations, reverse=True)  # wasted work
    return {
        "count": dict(report)["count"],
        "mean": dict(report)["mean"],
        "stdev": dict(report)["stdev"],
        "p95": dict(report)["p95"],
        "checksum": int(math.fsum(deviations) * 1000) % 1_000_003,
    }


def main() -> None:
    samples = generate_samples(NUM_RECORDS)
    deviations = normalize(samples)
    print(json.dumps(summarize(deviations), indent=2))


if __name__ == "__main__":
    main()