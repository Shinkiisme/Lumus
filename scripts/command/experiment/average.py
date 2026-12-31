"""Average aligned checkpoints with the same tokenizer and head label order."""

import argparse
import json
import sys
from pathlib import Path

import torch


def average(states):
    if len(states) < 2 or any(s.keys() != states[0].keys() for s in states):
        raise ValueError("Expected at least two checkpoints with the same keys")
    combined = {}
    for key, value in states[0].items():
        tensors = [s[key] for s in states]
        if any(t.shape != value.shape or t.dtype != value.dtype for t in tensors):
            raise ValueError(f"Incompatible tensor for {key}")
        if (
            not value.is_floating_point()
            or key == "enc.embeddings.word_embeddings.weight"
        ):
            if any(not torch.equal(value, t) for t in tensors[1:]):
                raise ValueError(f"Expected identical frozen tensor for {key}")
            combined[key] = value
        else:
            combined[key] = torch.stack(tensors).mean(0)
    return combined


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("dest", type=Path)
    parser.add_argument("checkpoints", type=Path, nargs="+")
    args = parser.parse_args()
    if args.dest.exists():
        raise FileExistsError(args.dest)
    states = [
        torch.load(f, map_location="cpu", weights_only=True, mmap=True)
        for f in args.checkpoints
    ]
    result = average(states)
    sources = {f.parent / "train.txt" for f in args.checkpoints}
    texts = sorted({t for f in sources for t in f.read_text().splitlines()})
    config = {
        "command": sys.argv,
        "weights": "uniform",
        "seed": None,
        "sources": [str(x.resolve()) for x in args.checkpoints],
        "output": str(args.dest.resolve()),
    }
    args.dest.mkdir()
    torch.save(result, args.dest / "epoch-1.pt")
    (args.dest / "train.txt").write_text("".join(t + "\n" for t in texts))
    (args.dest / "config.json").write_text(json.dumps(config, indent=2))


if __name__ == "__main__":
    main()
