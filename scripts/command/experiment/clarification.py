"""Predict a missing field only after a calendar preview has asked for clarification."""

import argparse
import hashlib
import json
import sys
from collections import Counter
from pathlib import Path

import numpy as np

from compact import WORD, Reader

FIELDS = ("target", "time", "day", "what")


def vector(reader, text):
    tokens = list(WORD.finditer(text))
    if not 0 < len(tokens) <= 126:
        return None
    w = reader.encode(tokens, [0] * len(tokens))
    if w is None:
        return None
    return np.concatenate([w.mean(0), w.max(0)]).astype(float)


def fit_questions(reader, examples):
    # Center and normalize frozen representations, then solve ridge regression
    # in the smaller example space. No example texts are stored in the model.
    xs = []
    ys = []
    for r in examples:
        if r.get("ask") is None:
            continue
        x = vector(reader, r["text"])
        if x is None:
            raise ValueError("Unsupported training request")
        xs.append(x)
        ys.append(FIELDS.index(r["ask"]))
    if len(set(ys)) != len(FIELDS):
        raise ValueError("Expected examples for every clarification type")
    center = np.mean(xs, axis=0)
    x = xs - center
    x /= np.maximum(np.linalg.norm(x, axis=1, keepdims=True), 1e-8)
    y = np.eye(len(FIELDS))[ys]
    weights = x.T @ np.linalg.solve(x @ x.T + np.eye(len(x)), y)
    return {
        "center": center.tolist(),
        "weights": weights.tolist(),
        "counts": Counter(FIELDS[i] for i in ys),
    }


def refine(reader, model, text, effects):
    if (
        model is None
        or len(effects) != 1
        or set(effects[0]) != {"ask"}
        or effects[0]["ask"] not in FIELDS
    ):
        return effects
    x = vector(reader, text)
    if x is None:
        return effects
    scores = (x - model["center"]) @ model["weights"]
    if scores.max() <= 0:
        return effects
    return [{"ask": FIELDS[int(scores.argmax())]}]


def checksum(p):
    with p.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("pack", type=Path)
    p.add_argument("output", type=Path)
    p.add_argument("--train", type=Path, nargs="+", required=True)
    a = p.parse_args()
    if a.output.exists():
        raise FileExistsError(a.output)
    rows = (json.loads(line) for f in a.train for line in f.read_text().splitlines())
    model = fit_questions(Reader(a.pack, lowercase=True), rows)
    model.update(
        command=sys.argv,
        seed=None,
        output=str(a.output.resolve()),
        pack={
            f: checksum(a.pack / f)
            for f in ("int8.onnx", "labels.json", "weights.npz", "tokenizer.json")
        },
        inputs={str(f): checksum(f) for f in a.train},
    )
    with a.output.open("x") as f:
        json.dump(model, f)
    print(model["counts"])


if __name__ == "__main__":
    main()
