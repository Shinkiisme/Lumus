"""Generate typed paraphrases only from the annotated training snapshot."""

import argparse
import json
import random
import unicodedata
from pathlib import Path


def fold(text):
    return "".join(
        c
        for c in unicodedata.normalize("NFD", text.lower().replace("đ", "d"))
        if unicodedata.category(c) != "Mn"
    )


def render(row, replace):
    """Preserve step boundaries and untouched spans, including repeated names."""
    _, text, steps, begins = row
    heads = []
    parts = []
    if len(begins) != len(steps) or not begins or begins[0] != 0:
        raise ValueError("Invalid step offsets")
    for (head, fields), start, end in zip(
        steps, begins, begins[1:] + [len(text)], strict=True
    ):
        out = []
        cursor = start
        for key, value in fields:
            pos = text.index(value, cursor, end)
            out.extend([text[cursor:pos], f"[{key}:{replace(key, value)}]"])
            cursor = pos + len(value)
        out.append(text[cursor:end])
        heads.append(" ".join(head))
        parts.append("".join(out).strip())
    return " + ".join(heads) + "\t" + " || ".join(parts)


def paraphrases(rows, seed):
    rng = random.Random(seed)
    courses = sorted(
        {
            v
            for _, _, steps, _ in rows
            for _, fields in steps
            for key, v in fields
            if key == "course" and 2 <= len(v.split()) <= 4
        }
    )
    if not courses:
        raise ValueError("No course names in training data")
    seen = set()
    for row in rows:
        _, text, steps, _ = row
        fields = [(k, v) for _, f in steps for k, v in f]
        if not fields or any(h[0] in {"none", "cannot"} for h, _ in steps):
            continue
        names = {}

        def replace(key, value, names=names):
            key = key.removeprefix("x")
            if key not in {"course", "item", "title"}:
                return value
            if (key, value) not in names:
                if key == "course":
                    # Expose abbreviations and long names while retaining a typed span.
                    full = rng.choice(courses)
                    variants = [
                        full.title(),
                        full.upper(),
                        "".join(x[0] for x in full.split()).upper(),
                        full
                        + " "
                        + rng.choice(["thực hành", "nâng cao", "ứng dụng", "2"]),
                    ]
                else:
                    variants = [
                        value.title(),
                        value + " " + rng.choice(courses),
                        value
                        + " "
                        + rng.choice(
                            [
                                "cho nhóm",
                                "ở thư viện",
                                "bản cuối",
                                "phần 2",
                                "với lớp trưởng",
                                "đợt một",
                            ]
                        ),
                    ]
                    if key == "item":
                        variants.extend(
                            [value.upper(), value + " " + str(rng.randint(1, 12))]
                        )
                names[key, value] = rng.choice(variants)
            return names[key, value]

        if any(k.removeprefix("x") in {"course", "item", "title"} for k, _ in fields):
            line = render(row, replace)
            if rng.random() < 0.22:
                line = fold(line)
            if line not in seen and line != render(row, lambda _k, v: v):
                seen.add(line)
                yield line
        if (
            len(steps) == 1
            and steps[0][0][0]
            in {
                "set",
                "off",
                "on",
                "delete",
                "add",
                "done",
                "remind",
                "undone",
            }
            and rng.random() < 0.24
        ):
            # Counterexamples retain the original names, times and action words.
            pattern = rng.choice(
                [
                    "đừng làm theo câu này nhé: {}",
                    "định nhờ {} mà thôi khỏi",
                    "{}, à thôi đừng làm nữa",
                    "tui tính bảo {} nhưng đổi ý rồi",
                    "ví dụ nói “{}” thì được hả",
                    "hồi nãy tính {} mà giờ không cần nữa",
                    "nếu nói {} thì sao ta",
                ]
            )
            utterance = pattern.format(text)
            if rng.random() < 0.25:
                utterance = fold(utterance)
            line = "none\t" + utterance
            if line not in seen:
                seen.add(line)
                yield line


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("training", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--seed", type=int, required=True)
    args = parser.parse_args()
    rows = [json.loads(line) for line in args.training.read_text().splitlines()]
    with args.output.open("x") as f:
        for line in paraphrases(rows, args.seed):
            print(line, file=f)
