"""Compare whole-message and per-clause proposals using one shared E5 pack."""

import argparse
import json
import sys
import time
from pathlib import Path

import numpy as np

from bench import measure, right
from clauses import ClauseReader
from compact import Reader
from rank_experiment import digest, preview_stream
from ranker import choose, features


def route(whole, decomposed):
    """Use the clause specialist only when it actually proposes multiple steps."""
    if any(step.split()[0] in {"none", "cannot"} for step in whole.split(" ; ")):
        return whole
    return decomposed if " ; " in decomposed else whole


def compare(binary, packs, models, split, now):
    primary, other, specialist = packs
    a, b = models
    if (
        a["width"] != b["width"]
        or a["clause_weights"] != [-1, -1]
        or b["clause_weights"][1] != -1
        or b["clause_weights"][0] < 0
    ):
        raise ValueError("Expected two whole-message readers and one clause specialist")
    for model, paths in ((a, (primary, other)), (b, (specialist, other))):
        if len(model["packs"]) != 2 or any(
            digest(d / name) != checksum
            for d, asset in zip(paths, model["packs"], strict=True)
            for name, checksum in asset.items()
        ):
            raise ValueError("Mismatched encoder assets")
    readers = [
        Reader(primary, lowercase=True),
        Reader(other, lowercase=True),
        ClauseReader(specialist, lowercase=True, local_weight=b["clause_weights"][0]),
    ]
    labels = []
    results = {k: [] for k in ("whole", "specialist", "routed")}
    elapsed = []
    covered = changed = improved = regressed = multiple = chain_covered = 0
    stream = preview_stream(binary, readers, split, False, now, a["width"])
    for calendar, previews, row, beams, start in stream:
        whole = choose(
            a["weights"], features(row["text"], calendar, beams[:2], previews)
        )
        specialist_plan = choose(
            b["weights"],
            features(row["text"], calendar, [beams[2], beams[1]], previews),
        )
        routed = route(whole, specialist_plan)
        elapsed.append((time.perf_counter() - start) * 1000)
        labels.append(row)
        for key, plan in [
            ("whole", whole),
            ("specialist", specialist_plan),
            ("routed", routed),
        ]:
            results[key].append(previews[plan])
        multiple += " ; " in specialist_plan
        changed += previews[routed] != previews[whole]
        before = right(previews[whole], row, True)
        after = right(previews[routed], row, True)
        improved += after and not before
        regressed += before and not after
        possible = any(right(e, row, True) for e in previews.values())
        covered += possible
        chain_covered += possible and row["group"] == "chain"
    if not labels:
        raise ValueError("No examples")
    return {
        "metrics": {
            name: measure(predictions, labels) for name, predictions in results.items()
        },
        "multiple": multiple,
        "changed": changed,
        "improved": improved,
        "regressed": regressed,
        "covered": covered,
        "chain_covered": chain_covered,
        "p50_ms": float(np.median(elapsed)),
        "p95_ms": float(np.percentile(elapsed, 95)),
    }


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("binary", type=Path)
    p.add_argument("output", type=Path)
    p.add_argument("--packs", type=Path, nargs=3, required=True)
    p.add_argument("--models", type=Path, nargs=2, required=True)
    p.add_argument("--split", type=Path, required=True)
    p.add_argument("--now", default="2027-03-10T14:20:00")
    args = p.parse_args()
    if args.output.exists():
        raise FileExistsError(args.output)
    models = [json.loads(f.read_text()) for f in args.models]
    result = compare(args.binary, args.packs, models, args.split, args.now)
    result.update(
        command=sys.argv,
        output=str(args.output.resolve()),
        seed=None,
        now=args.now,
        hashes={
            str(f): digest(f)
            for f in [
                args.binary,
                *args.models,
                args.split / "calendar.jsonl",
                args.split / "test.jsonl",
            ]
        },
    )
    with args.output.open("x") as f:
        json.dump(result, f, indent=2)
    print(
        {
            name: (m["strict"], m["strict_chain"], m["strict_wrong_cards"])
            for name, m in result["metrics"].items()
        }
    )


if __name__ == "__main__":
    main()
