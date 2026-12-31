"""Measure a frozen pack and an immutable calendar. Only write aggregate results."""

import argparse
import json
import math
import os
import resource
import subprocess
import time
import unicodedata
from collections import Counter
from pathlib import Path

import numpy as np

from compact import WORD, Reader


def similar_title(left, right):
    def words(s):
        s = unicodedata.normalize("NFD", s.lower().replace("đ", "d"))
        plain = "".join(c for c in s if unicodedata.category(c) != "Mn")
        return {w for w in WORD.findall(plain) if w.isalnum()} - {
            "di",
            "viec",
            "cai",
            "buoi",
            "mot",
            "cho",
            "minh",
            "vs",
            "voi",
            "mon",
        }

    a, b = words(left), words(right)
    return bool(a & b) and 2 * len(a & b) >= min(len(a), len(b))


def same(x, y, strict):
    if x.keys() != y.keys():
        return False
    if "show" in x:
        return set(x["show"]) == set(y["show"])
    if not strict:
        for kind in ("new", "sessions"):
            if kind in x:
                a, b = x[kind], y[kind]
                keys = (
                    ("date", "time", "remind")
                    if kind == "new"
                    else ("count", "to", "minutes", "part")
                )
                return similar_title(a["title"], b["title"]) and all(
                    a.get(k) == b.get(k) for k in keys
                )
    return x == y


def merged(effects):
    """Two changes of one thing are the same calendar as one change with both."""
    out, own = [], {}
    for x in effects:
        if "id" not in x:
            out.append(x)
        elif x["id"] in own:
            own[x["id"]].update(x)
        else:
            own[x["id"]] = dict(x)
            out.append(own[x["id"]])
    return out


def right(effects, row, strict=False):
    effects = merged(effects)
    if row["ask"]:
        return (
            effects == [{"ask": row["ask"]}]
            if strict
            else any("ask" in x for x in effects)
        )
    for expected in map(merged, row["ok"]):
        if len(effects) != len(expected):
            continue
        left = list(expected)
        for x in effects:
            match = next((y for y in left if same(x, y, strict)), None)
            if match is None:
                break
            left.remove(match)
        else:
            return True
    return False


def card(e):
    return any("id" in x or "new" in x or "sessions" in x for x in e) and not any(
        "ask" in x for x in e
    )


def prefer_simple(candidates, results):
    """Favor fewer operations and one-off changes among similarly scored readings."""

    def score(i):
        log_weight, plan = candidates[i]
        steps = plan.split(" ; ")
        recurring = sum("onward" in step.partition(" | ")[0].split() for step in steps)
        return log_weight - (len(steps) - 1 + recurring)

    candidate = results[max(range(len(candidates)), key=score)]
    # Never promote an edit over a leading clarification, lookup or refusal.
    if card(candidate) and not card(results[0]):
        return results[0]
    return candidate


def decide(candidates, results):
    # Combine readings that lead to the same proposal. An ambiguity stays an ambiguity.
    weights = Counter()
    penalized = Counter()
    sample = {}
    for (score, plan), e in zip(candidates, results, strict=True):
        key = tuple(sorted(json.dumps(x, sort_keys=True) for x in e))
        weights[key] += math.exp(score - candidates[0][0])
        # Reproduce the pre-handoff candidate picker as a comparator.
        penalty = 0.0
        if any("ask" in x for x in e):
            penalty = 2.0
        elif (
            not e
            and not plan.startswith(
                ("none", "cannot", "open", "theme", "get", "find", "undo", "quiet")
            )
        ) or any(x.get("show") == [] for x in e):
            penalty = 2.5
        penalized[key] += math.exp(score - candidates[0][0] - penalty)
        sample.setdefault(key, e)
    best, mass = weights.most_common(1)[0]
    chosen = sample[best]
    # This share only describes the retained beam, it is not a calibrated probability.
    share = mass / sum(weights.values())
    clarify = [{"ask": "target"}]
    guarded = chosen
    if card(chosen) and (share < 0.95 or chosen != results[0]):
        guarded = clarify
    limited = guarded
    if card(guarded) and (
        len(guarded) != 1
        or "delete" in guarded[0]
        or "sessions" in guarded[0]
        or " ; " in candidates[0][1]
    ):
        limited = clarify
    return {
        "first": results[0],
        "simple": prefer_simple(candidates, results),
        "penalized": sample[penalized.most_common(1)[0][0]],
        "pooled": chosen,
        "guarded": guarded,
        "single": limited,
    }


def measure(results, labels):
    out = Counter(
        total=len(labels),
        correct=0,
        cards=0,
        wrong_cards=0,
        asked=0,
        exact_ask=0,
        none_cards=0,
    )
    for e, v in zip(results, labels, strict=True):
        ok = right(e, v)
        out["correct"] += ok
        strict = right(e, v, True)
        out["strict"] += strict
        out["strict_" + v["group"]] += strict
        out["strict_wrong_cards"] += card(e) and not strict
        out["cards"] += card(e)
        out["wrong_cards"] += card(e) and not ok
        out["none_cards"] += card(e) and v["group"] == "none"
        out["asked"] += any("ask" in x for x in e)
        out["exact_ask"] += bool(v["ask"]) and e == [{"ask": v["ask"]}]
        out[v["group"]] += ok
    return dict(out)


def run(reader, proc, texts):
    def request(message):
        print(json.dumps(message), file=proc.stdin, flush=True)
        return json.loads(proc.stdout.readline())

    for line in proc.stdout:
        if line.strip() == "LUMUS_READY":
            break
    else:
        raise RuntimeError("Test binary does not include command::tests::preview_plans")
    timings = []
    choices = []
    for t in texts[:5] + texts:
        start = time.perf_counter()
        words = WORD.findall(t)
        marks = request({"words": words}) if len(words) <= 126 else []
        candidates = reader.read(t, marks)
        results = request({"plans": [p for _, p in candidates]})
        choices.append(decide(candidates, results))
        timings.append(1000 * (time.perf_counter() - start))
    return choices[5:], timings[5:]


def main():
    p = argparse.ArgumentParser()
    p.add_argument("binary", type=Path)
    p.add_argument("pack", type=Path)
    p.add_argument("split", type=Path)
    p.add_argument("output", type=Path)
    p.add_argument("--now", default="2027-03-10T14:20:00")
    p.add_argument("--precision", choices=["int8", "fp32"], default="int8")
    p.add_argument(
        "--lowercase", action="store_true", help="Lowercase encoder tokens only"
    )
    args = p.parse_args()
    lines = (args.split / "test.jsonl").read_text().splitlines()
    texts = [json.loads(line)["text"] for line in lines]
    assert len(texts) >= 5
    env = dict(
        os.environ,
        LUMUS_PLAN_CALENDAR=str(args.split / "calendar.jsonl"),
        LUMUS_PLAN_NOW=args.now,
    )
    with subprocess.Popen(
        [args.binary.resolve(), "--ignored", "--nocapture", "preview_plans"],
        env=env,
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        text=True,
    ) as proc:
        reader = Reader(args.pack, args.precision, lowercase=args.lowercase)
        choices, elapsed = run(reader, proc, texts)
        proc.stdin.close()
        proc.stdout.read()
        if proc.wait():
            raise RuntimeError("plan preview failed")
    labels = [json.loads(line) for line in lines]
    result = {
        "precision": args.precision,
        "lowercase": args.lowercase,
        "split": args.split.name,
        "now": args.now,
        "threads": 2,
        "seed": None,
        "p50_ms": np.median(elapsed),
        "p95_ms": np.percentile(elapsed, 95),
        "reader_peak_kib": resource.getrusage(resource.RUSAGE_SELF).ru_maxrss,
        "runner_peak_kib": resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss,
        "metrics": {
            policy: measure([c[policy] for c in choices], labels)
            for policy in choices[0]
        },
    }
    with args.output.open("x") as f:
        json.dump(result, f, indent=2)
    print(json.dumps(result))


if __name__ == "__main__":
    main()
