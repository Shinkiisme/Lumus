"""Teach the small model that tells a question from a request, command/models/ask.bin.

python train_ask.py --questions query.jsonl --calendars teach14/t01 ... --sets v2/test4 ...

The sentences next to this file are always used. Requests are also turned into polite requests
and into questions about the same action, so the action words alone decide nothing."""

import argparse
import json
import random
import re
import struct
import unicodedata
from pathlib import Path

import numpy as np
import scipy.sparse as sps
from sklearn.linear_model import LogisticRegression

ROOT = Path(__file__).resolve().parent
TEACH = ROOT / "teach"
OUTPUT = ROOT.parents[1] / "apps/desktop/src/command/models"
WIDTH = 32768
VIEW = {"show", "free", "sessions"}
VERBS = set(
    "doi chuyen huy xoa nghi nhac them tao dat sua chinh danh tick hoan tat bat keo lui cho bo "
    "ghi cai len set gia".split()
)
TAIL = re.compile(
    r"( (?:đi|nha|nhé|nhe|với|nghen|dùm|giùm|giúp mình|giúp|nha bạn|luôn|cái|hộ|giùm mình))+$"
)
YES = "được không|được hông|dc k|đc ko|được chứ|được không ạ|dc hem|được không bạn".split("|")
POLITE = [
    "{} {y}",
    "bạn {} giúp mình {y}",
    "nhờ bạn {} {y}",
    "{} giúp mình {y}",
    "bạn ơi {} giùm {y}",
    "có thể {} giúp mình không",
    "{} hộ mình {y}",
    "cho mình {} {y}",
    "phiền bạn {} giúp mình nhé",
    "bạn giúp mình {} với",
]
ABOUT = [
    "cách {}",
    "làm sao để {}",
    "làm thế nào để {}",
    "muốn {} thì làm sao",
    "{} thì làm thế nào",
    "{} ở đâu",
    "{} rồi hả",
    "{} rồi à",
    "mình đã {} chưa",
    "mình {} chưa nhỉ",
    "hồi nãy mình có {} không",
    "có nên {} không",
    "mình có nên {} không",
    "nếu {} thì có sao không",
    "{} có sao không",
    "{} có bị trùng không",
    "{} thì có mất gì không",
    "khi nào {}",
    "bao giờ {}",
    "ai {} vậy",
    "sao lại {}",
    "sao không {} được",
    "tại sao {}",
    "có phải {} không",
    "có {} không",
    "thầy có {} không",
    "thầy {} hả",
    "lumus có tự {} không",
    "app có {} không",
    "{} bằng cách nào",
    "hướng dẫn {}",
    "{} kiểu gì",
    "nãy mình {} phải không",
    "{} là sao",
    "đã {} đúng không",
    "trường có {} không",
    "lớp có {} không nhỉ",
]


def flat(t):
    t = unicodedata.normalize("NFD", t.lower().replace("đ", "d"))
    return "".join(c for c in t if unicodedata.category(c) != "Mn")


# The same as `bins` in command/ask.rs.
def bins(text):
    words = re.findall(r"[^\W_]+", flat(text))
    words = ["^"] + ["#" if w[0].isdigit() else w for w in words] + ["$"]
    found = set()
    for n in (1, 2, 3):
        for i in range(len(words) - n + 1):
            h = 2166136261
            for b in " ".join(words[i : i + n]).encode():
                h = (h ^ b) * 16777619 & 0xFFFFFFFF
            found.add(h % WIDTH)
    return sorted(found)


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--asked", type=Path, nargs="*", default=[Path(__file__).with_name("asked.txt")])
    p.add_argument("--questions", type=Path)
    p.add_argument("--calendars", type=Path, nargs="*", default=[])
    p.add_argument("--sets", type=Path, nargs="*", default=[])
    p.add_argument("--out", type=Path, default=OUTPUT / "ask.bin")
    a = p.parse_args()
    rows, requests = [], []

    def add(text, asks, weight=1.0):
        rows.append((text, asks, weight))
        if not asks and weight == 1:
            requests.append(text)

    for path in [*sorted(TEACH.glob("*.txt")), *a.asked]:
        for line in path.read_text().splitlines():
            kind, text = line.split("\t")[:2]
            kinds = set(kind.split("+"))
            if "none" not in kinds and ("question" not in kinds or len(kinds) == 1):
                add(re.sub(r"\[\w+:([^\]]*)\]", r"\1", text), "question" in kinds)
                # Names on the calendar are hidden before asking the model.
                hidden = re.sub(r"\[(?:course|item|title):[^\]]*\]", "x", text)
                if hidden != text:
                    add(re.sub(r"\[\w+:([^\]]*)\]", r"\1", hidden), "question" in kinds, 0.5)
    for path in a.calendars:
        for line in (path / "test.jsonl").read_text().splitlines():
            row = json.loads(line)
            add(row["text"], any(VIEW & e.keys() for e in (row["ok"] or [[]])[0]))
    for path in a.sets:
        for line in (path / "test.jsonl").read_text().splitlines():
            row = json.loads(line)
            if row["acts"]:
                # "Xem lịch thi" is answered in the chat.
                if row["acts"][0]["tool"] not in ("open_screen", "find_news"):
                    add(row["text"], False)
            elif row["label"] == "question":
                add(row["text"], True)
        # Short answers to an open card: "9h cơ", "phòng khác".
        for line in (path / "follow.jsonl").read_text().splitlines():
            row = json.loads(line)
            if row["want"] != "nothing":
                add(row["text"], False, 1.5)
    if a.questions:
        for line in a.questions.read_text().splitlines():
            row = json.loads(line)
            if row["split"] == "train" and row.get("label") not in (None, "unsupported"):
                add(row["text"], True, 0.4)

    rng = random.Random(3)
    cut = lambda t: TAIL.sub("", t.rstrip(".!? "))
    for text in rng.sample(requests, 1500):
        add(rng.choice(POLITE).format(cut(text), y=rng.choice(YES)), False, 0.5)
    short = [t for t in requests if flat(t).split()[0] in VERBS and len(t.split()) < 12]
    for text in rng.choices(short, k=1500):
        add(rng.choice(ABOUT).format(cut(text)), True, 0.5)

    found = [bins(t) for t, _, _ in rows]
    at = np.repeat(np.arange(len(rows)), [len(b) for b in found])
    x = sps.csr_matrix((np.ones(len(at)), (at, np.concatenate(found))), (len(rows), WIDTH))
    # A piece seen once or twice says more about its sentence than about asking.
    x = x @ sps.diags((np.asarray(x.sum(0)).ravel() > 2).astype(float))
    m = LogisticRegression(C=3, max_iter=3000).fit(
        x, [q for _, q, _ in rows], [w for _, _, w in rows]
    )
    scale = np.abs(m.coef_).max() / 127
    weights = np.round(m.coef_[0] / scale).astype(np.int8)
    a.out.write_bytes(struct.pack("<ff", scale, m.intercept_[0]) + weights.tobytes())
    print(len(rows), "sentences,", sum(q for _, q, _ in rows), "questions")


if __name__ == "__main__":
    main()
