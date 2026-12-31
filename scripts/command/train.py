"""Train with python train.py [annotated.txt ...]. Repeat paths to weight examples."""

import argparse
import datetime as dt
import json
import random
import re
import unicodedata
import zlib
from pathlib import Path

import numpy as np
import scipy.sparse as sps
import sklearn_crfsuite
from sklearn.feature_extraction import DictVectorizer
from sklearn.linear_model import LogisticRegression

ROOT = Path(__file__).resolve().parent
TEACH = ROOT / "teach"
OUTPUT = ROOT.parents[1] / "apps/desktop/src/command/models"
# Fixed reference for the date features in the annotated examples.
NOW = dt.date(2026, 12, 31)


def flat(t):
    t = unicodedata.normalize("NFD", t.lower().replace("đ", "d"))
    return "".join(c for c in t if unicodedata.category(c) != "Mn")


def toks(t):
    return re.findall(
        r"\d+(?:/\d+)+|\d+(?:[:hg]\d+)?[hg]?(?![\w])|[\w*]+(?:[/:]\w+)*|\?",
        re.sub(
            r"\b(\d{1,3}) ?(?:p|ph|phut|phút)\b",
            r"\1 phút",
            re.sub(
                r"\b(\d{1,2}) ?r\b",
                r"\1 rưỡi",
                re.sub(
                    r"\b(\d{1,2}) ?(?:t|tieng|tiếng)\b",
                    r"\1 tiếng",
                    unicodedata.normalize("NFC", t.lower()),
                ),
            ),
        ),
    )


D = {
    "khong": 0,
    "mot": 1,
    "hai": 2,
    "ba": 3,
    "bon": 4,
    "tu": 4,
    "nam": 5,
    "lam": 5,
    "sau": 6,
    "bay": 7,
    "bẩy": 7,
    "tam": 8,
    "chin": 9,
}
WN = r"(?:\d{1,2}|(?:hai|ba|bon|nam)? ?(?:muoi)(?: (?:mot|hai|ba|bon|tu|lam|nam|sau|bay|tam|chin))?|mot|hai|ba|bon|tu|nam|sau|bay|tam|chin)"


def num(s):
    s = s.strip()
    if s.isdigit():
        return int(s)
    w = s.split()
    if "muoi" in w:
        i = w.index("muoi")
        return (D[w[0]] if i else 1) * 10 + (D[w[i + 1]] if i + 1 < len(w) else 0)
    return D.get(w[0])


PER = r"sang|trua|chieu|toi|dem|khuya"


def clocks(f):
    "every clock time in the flat text: (start, end, HH:MM)"
    o = []
    for m in re.finditer(
        rf"(?:\b({PER})(?: (?:nay|mai|mot|kia))?(?: luc)? )?\b({WN})(?: ?(?:gio|h|g|:)(?: ?(kem) ({WN})(?: phut)?| ?(ruoi)| ?({WN})(?! ?(?:/|thang|tiet|buoi|ngay))(?: phut)?)?|( ruoi))(?: (kem) ({WN})(?: phut)?)?(?: ({PER})\b)?(?![\w/])",
        f,
    ):
        h = num(m[2])
        if h is None or h > 24:
            continue
        k = m[4] or m[9]
        mi = 30 if m[5] or m[7] else num(m[6]) if m[6] else 0
        if mi is None or mi > 59:
            continue
        p = m[10] or m[1]
        if (
            (
                p in ("chieu", "toi", "dem", "khuya")
                and h < 12
                and not (p in ("dem", "khuya") and h < 4)
            )
            or p == "trua"
            and h < 4
            or not p
            and 1 <= h <= 6
            and not (m[6] and len(m[2]) == 2)
        ):
            h += 12
        t = h * 60 + mi - (num(k) if k else 0)
        o.append((m.start(), m.end(), f"{t // 60 % 24:02}:{t % 60:02}"))
    return o


WD = {"hai": 0, "ba": 1, "tu": 2, "nam": 3, "sau": 4, "bay": 5}


def week(k):
    a = NOW - dt.timedelta(NOW.weekday()) + dt.timedelta(7 * k)
    return [a + dt.timedelta(i) for i in range(7)]


def days(f):
    "every day expression: (start, end, [dates it can mean])"
    o = []
    add = lambda m, d: o.append((m.start(), m.end(), [x.isoformat() for x in d]))
    for m in re.finditer(
        r"\b(?:thu (hai|ba|tu|nam|sau|bay|[2-7])|t([2-7])|(chu nhat|cn|chu nhut))\b(?: (tuan sau nua|tuan sau|tuan toi|tuan nay|toi|nay|sau))?",
        f,
    ):
        w = (
            6
            if m[3]
            else (int(m[2]) - 2 if m[2] else WD[m[1]] if m[1] in WD else int(m[1]) - 2)
        )
        if m[4] == "tuan sau nua":
            d = week(2)[w]
        elif m[4] in ("tuan sau", "tuan toi"):
            d = week(1)[w]
        else:
            d = NOW + dt.timedelta((w - NOW.weekday()) % 7 or 7)
        add(m, [d])
    for m in re.finditer(
        r"\b(?:(hom nay|bua nay|sang nay|trua nay|chieu nay|toi nay|dem nay|^nay)|(ngay mai|bua mai|sang mai|trua mai|chieu mai|toi mai|mai)|(ngay kia|ngay mot|bua mot|sang mot|chieu mot|toi mot|mot(?= (?:nha|nhe|nghi|di|hoc)\b|$)))\b",
        f,
    ):
        add(m, [NOW + dt.timedelta(0 if m[1] else 1 if m[2] else 2)])
    for m in re.finditer(
        rf"\b(\d{{1,2}})(?:/| thang )(\d{{1,2}})(?:/\d{{2,4}})?\b|\b(?:ngay|mung|mong|hom) ({WN})(?: thang ({WN}|gieng))?\b|\b({WN}) thang ({WN})\b",
        f,
    ):
        a, b = [
            (num(x) if x != "gieng" else 1) if x else None
            for x in ((m[1], m[2]) if m[1] else (m[3], m[4]) if m[3] else (m[5], m[6]))
        ]
        for k in range(13):
            q = NOW.month - 1 + k
            y, mm = NOW.year + q // 12, q % 12 + 1
            if b and b != mm:
                continue
            try:
                d = dt.date(y, mm, a)
            except (ValueError, TypeError):
                continue
            if d >= NOW:
                add(m, [d])
                break
    for m in re.finditer(
        r"\b(?:(cuoi tuan sau|cuoi tuan toi)|(cuoi tuan(?: nay)?)|(dau tuan(?: sau| toi)?)|(tuan sau nua)|(tuan sau|tuan toi)|(tuan nay))\b",
        f,
    ):
        add(
            m,
            week(1)[5:]
            if m[1]
            else week(0)[5:]
            if m[2]
            else week(1)[:2]
            if m[3]
            else week(2)
            if m[4]
            else week(1)
            if m[5]
            else [x for x in week(0) if x >= NOW],
        )
    o.sort(key=lambda x: (x[0], -x[1]))
    r = []
    for x in o:
        if not r or x[0] >= r[-1][1]:
            r.append(x)
    return r


ROOM = r"\b(?:(?:hoi truong|giang duong|phong may|phong thi nghiem|ptn)(?: (?:[a-z]\b|\d{1,3}))?|san [a-e]\b|(?:gd|nv|cs|[a-k])\.? ?\d{1,3}[a-z]?(?:\.\d+)?|online|truc tuyen|zoom|meet|teams)\b"


def parse(line):
    k, s = line.rstrip("\n").split("\t", 1)
    W = []
    T = []
    for m in re.finditer(r"\[(\w+):([^\]]*)\]|([^\[]+)", s):
        w = toks(m[2] if m[1] else m[3])
        W += w
        T += (
            [("B-" if i == 0 else "I-") + m[1] for i in range(len(w))]
            if m[1]
            else ["O"] * len(w)
        )
    return k, W, T


def shape(w):
    return (
        "n"
        if w.isdigit()
        else "h"
        if re.fullmatch(r"\d+[:hg]\d*", w)
        else "d"
        if re.fullmatch(r"\d+/\d+.*", w)
        else "r"
        if re.fullmatch(ROOM.replace(r"\b", ""), w)
        else "m"
        if re.search(r"\d", w)
        else "a"
    )


def marks(ws):
    "what the fixed readers see at each word"
    f = " ".join(ws)
    p = []
    n = 0
    for w in ws:
        p.append(n)
        n += len(w) + 1
    g = [set() for _ in ws]
    for k, L in (
        ("D", days(f)),
        ("R", [(m.start(), m.end()) for m in re.finditer(ROOM, f)]),
        (
            "T",
            [
                x
                for x in clocks(f)
                if re.search(
                    r"gio|\dh|\d ?h|\dg|:|ruoi|\b(?:sang|chieu|toi|trua)",
                    f[x[0] : x[1]],
                )
            ],
        ),
    ):
        for x in L:
            for i, a in enumerate(p):
                if x[0] <= a < x[1]:
                    g[i].add(k)
    return g


def feats(W, gc, gi):
    F = [flat(w) for w in W]
    M = marks(F)
    o = []
    for i in range(len(W)):
        d = {"b": 1.0}
        for k in range(-3, 4):
            j = i + k
            if not 0 <= j < len(W):
                d[f"{k}x"] = 1.0
                continue
            d[f"{k}f{F[j]}"] = 1.0
            s = shape(F[j])
            d[f"{k}s{s}"] = 1.0
            for m in sorted(M[j]):
                d[f"{k}m{m}"] = 1.0
            if gc[j]:
                d[f"{k}C{gc[j]}"] = 1.0
            if gi[j]:
                d[f"{k}I"] = 1.0
            if k == 0:
                d["w" + W[j]] = 1.0
                d["p" + F[j][:2]] = 1.0
        for k in (-2, -1, 0, 1):
            if 0 <= i + k and i + k + 1 < len(W):
                d[f"{k}g{F[i + k]} {F[i + k + 1]}"] = 1.0
        o.append(d)
    return o


def simgaz(T, r):
    "pretend the course and item lists of a student matched these words, with misses and false hits"
    gc = [""] * len(T)
    gi = [False] * len(T)
    i = 0
    while i < len(T):
        j = i + 1
        while j < len(T) and T[j].startswith("I-"):
            j += 1
        k = T[i][2:]
        if k == "course" and r.random() < 0.88:
            for a in range(i, j):
                gc[a] = "s" if r.random() < 0.8 else "w"
        elif k == "item" and r.random() < 0.85:
            for a in range(i, j):
                gi[a] = r.random() < 0.8
        elif k in ("title", "doc", "topic"):
            q = 0.35 if k == "doc" and r.random() < 0.5 else 0.12
            for a in range(i, j):
                gi[a] = r.random() < q
        i = j
    for a in range(len(T)):
        if T[a] == "O" and r.random() < 0.012:
            gc[a] = "w"
        if T[a] == "O" and r.random() < 0.02:
            gi[a] = True
    return gc, gi


SHOW = {
    "course": "xmon",
    "item": "xbai",
    "title": "xviec",
    "date": "xngay",
    "ndate": "xngaymoi",
    "time": "xgio",
    "ntime": "xgiomoi",
    "room": "xphong",
    "nroom": "xphongmoi",
    "shift": "xlui",
    "before": "xtruoc",
    "doc": "xtailieu",
    "topic": "xchude",
    "kind": None,
    "onward": None,
}


def delex(W, T):
    o = []
    for w, t in zip(W, T):
        k = t[2:]
        s = SHOW.get(k) if k else None
        if s:
            if t[0] == "B" or not o or o[-1] != s:
                o.append(s)
        else:
            o.append(w)
    return " ".join(o)


class Tagger:
    def __init__(s, lines, c1=0.08, c2=0.05, seed=0, copies=2):
        r = random.Random(seed)
        X = []
        Y = []
        for _, W, T in lines:
            for c in range(copies):
                w = [flat(x) for x in W] if c and r.random() < 0.5 else W
                X.append(feats(w, *simgaz(T, r)))
                Y.append(T)
        s.m = sklearn_crfsuite.CRF(algorithm="lbfgs", c1=c1, c2=c2, max_iterations=90)
        s.m.fit(X, Y)


B = 32768


def h(s):
    x = 2166136261
    for b in s.encode():
        x = ((x ^ b) * 16777619) & 0xFFFFFFFF
    return x % B


def bins(t):
    w = [x for x in re.split(r"[^0-9a-zA-Z_À-ỹ]+", t.replace("_", " ")) if x]
    o = set()
    for x in w:
        p = f"<{x}>"
        for n in (3, 4, 5):
            for i in range(len(p) - n + 1):
                o.add(h(p[i : i + n]))
    for i in range(len(w)):
        for n in (1, 2, 3):
            if i + n <= len(w):
                o.add(B + h("w:" + " ".join(w[i : i + n])))

    return sorted(o)


def vec(rows):
    I = []
    J = []
    for i, (W, T) in enumerate(rows):
        b = bins(flat(" ".join(W)) + " " + flat(delex(W, T)))
        I += [i] * len(b)
        J += b
    return sps.csr_matrix((np.ones(len(J)), (I, J)), shape=(len(rows), 2 * B))


class Head:
    "command head in the format of the engine Lumus ships"

    def __init__(s, lines, C=0.3, seed=0):
        r = random.Random(seed)
        X = []
        y = []
        for k, W, T in lines:
            X.append((W, T))
            y.append(k)
            X.append(
                (
                    [flat(w) for w in W],
                    ["O" if t != "O" and r.random() < 0.15 else t for t in T],
                )
            )
            y.append(k)
        m = LogisticRegression(C=C, max_iter=200, class_weight="balanced").fit(
            vec(X), y
        )
        s.k = list(m.classes_)
        s.s = np.abs(m.coef_).max(1) / 127
        s.W = np.round(m.coef_ / s.s[:, None]).astype(np.int8)
        s.b = m.intercept_

    def __call__(s, W, T):
        b = bins(flat(" ".join(W)) + " " + flat(delex(W, T)))
        x = s.b + s.s * s.W[:, b].astype(int).sum(1)
        p = np.exp(x - x.max())
        p /= p.sum()
        return dict(zip(s.k, p))


def glue(one, r, n=700):
    "two single requests joined by a common joining word"
    C = [(k, W, T) for k, W, T in one if k not in ACT and 3 <= len(W) <= 14]
    o = []
    for _ in range(n):
        a, b = r.sample(C, 2)
        j = r.choice(
            [
                ["rồi"],
                ["rồi"],
                ["r"],
                ["xong"],
                ["và"],
                ["với"],
                ["roi"],
                ["va"],
                ["xong", "rồi"],
                ["sau", "đó"],
                ["đồng", "thời"],
                [],
            ]
        )
        W = a[1] + j + b[1]
        c = {len(a[1])} if not j or r.random() < 0.35 else set()
        o.append((W, c, a[2] + ["O"] * len(j) + b[2], len(a[1])))
    return o


ACT = ("question", "none")


def commas(t):
    "words, and after which word a comma or full stop stands"
    W = []
    c = set()
    for p in re.split(r"[,;.!](?=\s|$)", t):
        w = toks(p)
        if w:
            W += w
            c.add(len(W))
    return W, c - {len(W)}


JOIN = {
    "r",
    "&",
    "doi",
    "bat",
    "mo",
    "nhac",
    "tat",
    "them",
    "roi",
    "va",
    "voi",
    "xong",
    "con",
    "dong",
    "sau",
    "luon",
    "kem",
    "tien",
    "a",
    "nua",
}


class Splitter:
    "learned: does a second request start at this word?"

    def __init__(s, rows, intent):
        s.i = intent
        X = []
        y = []
        s.start = {flat(W[at]) for W, c, T, at in rows if at > 0} | JOIN
        for W, c, T, at in rows:
            for k in s.places(W, c):
                X.append(s.f(W, c, T, k))
                y.append(k == at)
        s.v = DictVectorizer()
        s.m = LogisticRegression(
            C=2, max_iter=400, class_weight={True: 1.5, False: 1}
        ).fit(s.v.fit_transform(X), y)
        print("split places", len(y), "true", sum(y))

    def places(s, W, c):
        return [k for k in range(2, len(W) - 1) if k in c or flat(W[k]) in s.start]

    def f(s, W, c, T, k):
        F = [flat(w) for w in W]
        d = {
            "b": 1.0,
            "w" + F[k]: 1.0,
            "n" + F[k + 1]: 1.0,
            "p" + F[k - 1]: 1.0,
            "wn" + F[k] + F[k + 1]: 1.0,
        }
        if k in c:
            d["comma"] = 1.0
        G = []
        for n, a, b in (("L", 0, k), ("R", k, len(W))):
            for t in {x[2:] for x in T[a:b] if x != "O"}:
                d[n + t] = 1.0
            P = s.i(W[a:b], T[a:b])
            g = max(P, key=P.get)
            d[n + "cmd"] = 1 - P.get("question", 0) - P.get("none", 0)
            d[n + "sure"] = P[g] * (g not in ACT)
            G.append((g, P[g]))
        L = {x[2:] for x in T[:k] if x != "O"}
        R = {x[2:] for x in T[k:] if x != "O"}
        for t in L & R:
            d["both" + t] = 1.0
        d["bothsure"] = min(
            G[0][1] * (G[0][0] not in ACT), G[1][1] * (G[1][0] not in ACT)
        )
        d["differ"] = d["bothsure"] * (G[0][0] != G[1][0])
        d["short"] = float(len(W) - k < 3)
        return d


def read_rows(fs):
    one = []
    two = []
    for f in fs:
        for line in f.read_text(encoding="utf8").splitlines():
            if "\t" not in line:
                continue
            k, x = line.split("\t", 1)
            if "+" in k and "||" in x:
                a, b = x.split("||", 1)
                ka, kb = k.split("+", 1)
                _, Wa, Ta = parse("x\t" + a)
                _, Wb, Tb = parse("x\t" + b)
                raw = re.sub(r"\[\w+:([^\]]*)\]", r"\1", a + " " + b)
                W, c = commas(raw)
                if W == Wa + Wb:
                    two.append((W, c, Ta + Tb, len(Wa)))
                one += [(ka, Wa, Ta)]
                j = 0
                while j < len(Wb) - 2 and flat(Wb[j]) in JOIN and Tb[j] == "O":
                    j += 1
                if any(
                    flat(w)
                    in (
                        "nhac",
                        "nghi",
                        "doi",
                        "chuyen",
                        "mo",
                        "tai",
                        "them",
                        "xong",
                        "danh",
                        "bat",
                        "tat",
                        "dat",
                        "luu",
                        "huy",
                        "ghi",
                        "tao",
                        "note",
                        "hoc",
                    )
                    for w in Wb[j:]
                ):
                    one.append(
                        (
                            kb,
                            Wb[j:],
                            [
                                "B-" + t[2:] if n == 0 and t[:2] == "I-" else t
                                for n, t in enumerate(Tb[j:])
                            ],
                        )
                    )
            else:
                kk, W, T = parse(line)
                one.append((kk, W, T))
                W2, c = commas(re.sub(r"\[\w+:([^\]]*)\]", r"\1", x))
                if W2 == W:
                    two.append((W, c, T, -1))
    return one, two


def write(output, name, metadata, data=b""):
    header = json.dumps(metadata, ensure_ascii=False, separators=(",", ":")).encode()
    blob = zlib.compress(header + b"\n" + data, level=9)
    (output / name).write_bytes(blob)
    print(name, len(blob), "bytes")


def train(files, seed, output):
    one, two = read_rows(files)
    r = random.Random(seed)
    tg = Tagger(one, seed=seed).m
    # The general and retired examples teach intent alone. Their spans are predictions.
    extra = []
    for name in ("general.txt", "retired.txt"):
        for line in (TEACH / name).read_text(encoding="utf8").splitlines():
            label, text = line.split("\t", 1)
            words = text.split()
            extra.append(
                (
                    label,
                    words,
                    tg.predict_single(
                        feats(words, [""] * len(words), [False] * len(words))
                    ),
                )
            )
    head = Head(one + extra, seed=seed)
    two += glue(one, r)
    r.shuffle(two)
    split = Splitter(two, head)
    output.mkdir(parents=True, exist_ok=True)
    write(
        output,
        "intent.bin",
        {"rows": list(zip(head.k, head.s, head.b)), "mask": SHOW},
        head.W.tobytes(),
    )
    tags = tg.classes_
    states = {}
    for (feature, tag), v in tg.state_features_.items():
        states.setdefault(feature, []).append((tags.index(tag), v))
    trans = [[tg.transition_features_.get((a, b), 0) for b in tags] for a in tags]
    write(output, "tagger.bin", {"tags": tags, "states": states, "trans": trans})
    write(
        output,
        "split.bin",
        {
            "start": sorted(split.start),
            "join": sorted(JOIN),
            "bias": split.m.intercept_[0],
            "weights": dict(zip(split.v.feature_names_, split.m.coef_[0])),
        },
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("files", nargs="*", type=Path)
    parser.add_argument("--output", type=Path, default=OUTPUT)
    parser.add_argument("--seed", type=int, default=0)
    args = parser.parse_args()
    files = args.files or [
        TEACH / (k + ".txt") for k in ("A", "B", "C", "D", "extra", "extra")
    ]
    print("seed", args.seed, "inputs", files, "output", args.output, flush=True)
    train(files, args.seed, args.output)
