"""Train or evaluate calendar ranking without mutating the underlying E5 packs."""

import argparse
import hashlib
import json
import os
import subprocess
import sys
import time
from pathlib import Path

import numpy as np

from bench import measure, prefer_simple, right
from clarification import refine
from clauses import ClauseReader
from compact import WORD, Reader
from ranker import choose, effect_key, features
from steps import linked_beams, prefix_rows, prefixes, step_features


def read_lines(path):
    return [json.loads(line) for line in path.read_text().splitlines()]


def preview_stream(
    binary, readers, split, training, now, width, *, steps=False, link=False
):
    path = split / "calendar.jsonl"
    calendar = read_lines(path)
    rows = read_lines(split / ("train.jsonl" if training else "test.jsonl"))
    env = dict(os.environ, LUMUS_PLAN_CALENDAR=str(path), LUMUS_PLAN_NOW=now)
    with subprocess.Popen(
        [binary.resolve(), "--ignored", "--nocapture", "preview_plans"],
        env=env,
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        text=True,
    ) as proc:

        def query(obj):
            print(json.dumps(obj), file=proc.stdin, flush=True)
            return json.loads(proc.stdout.readline())

        for line in proc.stdout:
            if line.strip() == "LUMUS_READY":
                break
        else:
            raise RuntimeError("Rust preview unavailable")
        for row in rows:
            text = row["text"]
            start = time.perf_counter()
            words = WORD.findall(text)
            marks = query({"words": words}) if len(words) <= 126 else []
            beams = [reader.read(text, marks, width) for reader in readers]
            if link:
                beams = linked_beams(calendar, beams)
            plans = list(dict.fromkeys(p for b in beams for _, p in b))
            if steps:
                plans = list(dict.fromkeys(x for p in plans for x in prefixes(p)))
            previews = dict(zip(plans, query({"plans": plans}), strict=True))
            yield calendar, previews, row, beams, start
        proc.stdin.close()
        proc.stdout.read()
        if proc.wait():
            raise RuntimeError("Rust preview failed")


def observe(binary, readers, split, training, now, width, *, steps=False, link=False):
    stream = preview_stream(
        binary, readers, split, training, now, width, steps=steps, link=link
    )
    for calendar, previews, row, beams, start in stream:
        extract = step_features if steps else features
        readings = list(extract(row["text"], calendar, beams, previews))
        # Incomplete prefixes are supervision only, never options for scoring.
        yield readings, {p: previews[p] for p, _ in readings}, row, beams, start
        if training and steps:
            for f, e, r in prefix_rows(row["text"], calendar, beams, previews, row):
                yield f, e, r, beams, start


def evaluate(weights, stream, *, reader=None, questions=None):
    refined = []
    rows = []
    candidates = []
    baseline = []
    secondary = []
    times = []
    covered = 0
    first_covered = 0
    improved = regressed = 0
    consensus = []
    missed = {}
    counts = {}
    for readings, previews, row, beams, start in stream:
        selected = choose(weights, readings)
        if questions is not None:
            refined.append(refine(reader, questions, row["text"], previews[selected]))
        times.append(1000 * (time.perf_counter() - start))
        candidates.append(previews[selected])
        baseline.append(prefer_simple(beams[0], [previews[p] for _, p in beams[0]]))
        if len(beams) > 1:
            secondary.append(
                prefer_simple(beams[1], [previews[p] for _, p in beams[1]])
            )
        # Pool normalized support for equivalent effects, weighting each encoder equally.
        support = {}
        for beam in beams:
            mass = np.exp([s - beam[0][0] for s, p in beam])
            for (_, p), w in zip(beam, mass / mass.sum(), strict=True):
                key = effect_key(previews[p])
                support[key] = support.get(key, 0) + w
        consensus.append(max(previews.values(), key=lambda e: support[effect_key(e)]))
        ranked_ok = right(previews[selected], row, True)
        was_ok = right(baseline[-1], row, True)
        improved += ranked_ok and not was_ok
        regressed += was_ok and not ranked_ok
        first_covered += any(right(previews[p], row, True) for _, p in beams[0])
        possible = any(right(e, row, True) for e in previews.values())
        covered += possible
        group = row["group"]
        missed[group] = missed.get(group, 0) + int(not possible)
        counts[group] = counts.get(group, 0) + 1
        rows.append(row)
    if not rows:
        raise ValueError("Empty evaluation set")
    result = {
        "baseline": measure(baseline, rows),
        "ranked": measure(candidates, rows),
        "covered": covered,
        "primary_covered": first_covered,
        "improved": improved,
        "regressed": regressed,
        "consensus": measure(consensus, rows),
        "missing_by_group": missed,
        "group_sizes": counts,
        "p50_ms": float(np.median(times)),
        "p95_ms": float(np.percentile(times, 95)),
    }
    if refined:
        result["refined"] = measure(refined, rows)
    if secondary:
        result["secondary"] = measure(secondary, rows)
    return result


def digest(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("binary", type=Path)
    p.add_argument("output", type=Path)
    p.add_argument("--packs", nargs="+", type=Path, required=True)
    mode = p.add_mutually_exclusive_group(required=True)
    mode.add_argument("--train", nargs="+", type=Path)
    mode.add_argument("--evaluate", type=Path)
    p.add_argument(
        "--steps",
        action="store_true",
        help="Learn from partial execution and score references",
    )
    p.add_argument(
        "--link", action="store_true", help="Preview unique calendar-name completions"
    )
    p.add_argument(
        "--questions",
        type=Path,
        help="Optional clarification checkpoint for evaluation",
    )
    p.add_argument("--checkpoint", type=Path)
    p.add_argument("--now", default="2027-03-10T14:20:00")
    p.add_argument("--width", choices=[8, 16], type=int, default=8)
    p.add_argument("--risk", type=float, default=1)
    p.add_argument("--penalty", type=float, default=10)
    p.add_argument(
        "--clause-weights",
        nargs="+",
        type=float,
        help="Local context fraction per pack. Use -1 for the original decoder.",
    )
    args = p.parse_args()
    weights = (
        args.clause_weights
        if args.clause_weights is not None
        else [-1.0] * len(args.packs)
    )
    if len(weights) != len(args.packs) or any(
        w != -1 and not 0 <= w <= 1 for w in weights
    ):
        p.error("Supply one weight per pack, each in [0,1] or -1")
    if args.output.exists():
        raise FileExistsError(args.output)
    if bool(args.evaluate) != bool(args.checkpoint):
        p.error("--evaluate requires --checkpoint; training creates a new checkpoint")
    assets = ("int8.onnx", "tokenizer.json", "weights.npz", "labels.json")
    packs = [{k: digest(path / k) for k in assets} for path in args.packs]
    readers = [
        Reader(path, lowercase=True)
        if w == -1
        else ClauseReader(path, lowercase=True, local_weight=w)
        for path, w in zip(args.packs, weights, strict=True)
    ]
    result = {
        "command": sys.argv,
        "output": str(args.output.resolve()),
        "seed": None,
        "packs": packs,
        "clause_weights": weights,
        "steps": args.steps,
        "link": args.link,
        "binary": digest(args.binary),
        "inputs": {
            str(f): digest(f)
            for split in (args.train or [args.evaluate])
            for f in (
                split / "calendar.jsonl",
                split / ("train.jsonl" if args.train else "test.jsonl"),
            )
        },
        "now": args.now,
        "width": args.width,
    }
    questions = None
    if args.questions:
        if args.train:
            p.error("--questions is for evaluation only")
        questions = json.loads(args.questions.read_text())
        if questions["pack"] != packs[0]:
            raise ValueError("Wrong encoder for question model")
        result["questions"] = digest(args.questions)
    if args.train:
        from train_ranker import fit

        rows = (
            (f, e, r)
            for split in args.train
            for f, e, r, _, _ in observe(
                args.binary,
                readers,
                split,
                True,
                args.now,
                args.width,
                steps=args.steps,
                link=args.link,
            )
        )
        result.update(fit(rows, args.penalty, args.risk))
        print("Training groups", result["groups"])
    else:
        checkpoint = json.loads(args.checkpoint.read_text())
        if any(checkpoint.get(k, False) != result[k] for k in ("steps", "link")):
            raise ValueError("Step or name-link policy changed")
        if checkpoint.get("clause_weights", [-1.0] * len(packs)) != weights:
            raise ValueError("Clause decoder changed")
        if checkpoint["width"] != args.width or checkpoint["packs"] != packs:
            raise ValueError("Beam width, pack contents or order changed")
        result["checkpoint"] = digest(args.checkpoint)
        result.update(
            evaluate(
                checkpoint["weights"],
                observe(
                    args.binary,
                    readers,
                    args.evaluate,
                    False,
                    args.now,
                    args.width,
                    steps=args.steps,
                    link=args.link,
                ),
                reader=readers[0],
                questions=questions,
            )
        )
        print("Strict", result["ranked"]["strict"], "of", result["ranked"]["total"])
        if "refined" in result:
            print("With clarification model", result["refined"]["strict"])
    with args.output.open("x") as f:
        json.dump(result, f, indent=2)


if __name__ == "__main__":
    main()
