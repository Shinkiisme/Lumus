"""CPU-only calendar-aware E5 inference, one encoder pass per request."""

import heapq
import json
import re
from pathlib import Path

import numpy as np
import onnxruntime as ort
from tokenizers import Tokenizer

WORD = re.compile(r"\w+|[^\w\s]")


def log_probs(x):
    return x - np.logaddexp.reduce(x, axis=-1, keepdims=True)


def combine(left, right, k):
    return heapq.nlargest(k, ((a + b, x + y) for a, x in left for b, y in right))


class Reader:
    def __init__(self, folder, precision="int8", *, lowercase=False):
        self.lowercase = lowercase
        folder = Path(folder)
        self.labels = json.loads((folder / "labels.json").read_text())
        self.tok = Tokenizer.from_file(str(folder / "tokenizer.json"))
        with np.load(folder / "weights.npz") as weights:
            self.w = dict(weights)
        opts = ort.SessionOptions()
        opts.intra_op_num_threads = 2
        opts.inter_op_num_threads = 1
        opts.add_session_config_entry("session.intra_op.allow_spinning", "0")
        self.net = ort.InferenceSession(
            str(folder / (precision + ".onnx")),
            opts,
            providers=["CPUExecutionProvider"],
        )
        tags = self.labels["tags"]
        self.allowed = np.array(
            [
                [0 if b[0] != "I" or b[1:] == a[1:] else -np.inf for b in tags]
                for a in tags
            ]
        )

    def project(self, x, key):
        return x @ self.w[key + ".weight"].T + self.w[key + ".bias"]

    def paths(self, p, k):
        """Top k BIO sequences with legal continuations."""
        _n, m = p.shape
        s = (p[0] + self.allowed[0])[None]
        back = []
        for x in p[1:]:
            c = (s[:, :, None] + self.allowed[None] + x[None, None]).reshape(-1, m)
            i = np.argpartition(-c, k - 1, axis=0)[:k]
            s = np.take_along_axis(c, i, 0)
            back.append(i)
        for idx in np.argsort(-s.ravel())[:k]:
            r, t = divmod(int(idx), m)
            path = [t]
            for i in reversed(back):
                r, t = divmod(int(i[r, t]), m)
                path.append(t)
            yield (
                float(s.ravel()[idx]),
                [self.labels["tags"][j] for j in reversed(path)],
            )

    def heads(self, w, k, previous=None):
        x = np.concatenate((w.mean(0), w.max(0)))
        logits = [self.project(x, key) for key in ("op", "kind", "flag")]
        # Optional residual trained on the preceding span of this same request.
        if previous is not None and "prev.weight" in self.w:
            state = np.concatenate((previous.mean(0), previous.max(0)))
            residual = self.w["prev.weight"] @ state
            logits = [
                a + b
                for a, b in zip(
                    logits,
                    np.split(residual, np.cumsum([len(v) for v in logits[:-1]])),
                    strict=True,
                )
            ]
        hs = [(0.0, [])]
        for key, scores in zip(("op", "kind"), logits[:2], strict=True):
            p = log_probs(scores)
            names = self.labels[key + "s"]
            hs = combine(
                hs,
                [
                    (float(p[i]), [names[i]] if names[i] != "-" else [])
                    for i in np.argsort(-p)[:k]
                ],
                k,
            )
        for name, logit in zip(self.labels["flags"], logits[2], strict=True):
            hs = combine(
                hs,
                [
                    (-float(np.logaddexp(0, logit)), []),
                    (-float(np.logaddexp(0, -logit)), [name]),
                ],
                k,
            )
        return hs

    def read(self, text, marks, k=8):
        words = list(WORD.finditer(text))
        if not words or len(words) > 126 or " | " in text or " ; " in text:
            return [(0.0, "none")]
        w = self.encode(words, marks)
        if w is None:
            return [(0.0, "none")]
        return self.decode(words, marks, w, k)

    def encode(self, words, marks):
        # Keep original offsets for copied titles, abbreviations and room names.
        tokens = [m[0].lower() if self.lowercase else m[0] for m in words]
        pieces = self.tok.encode(tokens, is_pretokenized=True)
        if len(pieces.ids) > 128 or len(marks) != len(words):
            return None
        starts = {}
        codes = []
        for i, j in enumerate(pieces.word_ids):
            if j is not None:
                starts.setdefault(j, i)
            codes.append(0 if j is None else marks[j] + 1)
        if len(starts) != len(words):
            return None
        x = self.w["tokens"][pieces.ids] * self.w["scale"][pieces.ids]
        x += self.w["mark.weight"][codes] * (np.linalg.norm(x, axis=1).mean() / 20)
        w = self.net.run(None, {"x": x[None]})[0][0, list(starts.values())]
        return w

    def decode(self, words, marks, w, k):
        paths = list(self.paths(log_probs(self.project(w, "tag")), k))
        cuts = [(0.0, [0])]
        for i, (no, yes) in enumerate(log_probs(self.project(w, "cut"))[1:], 1):
            cuts = combine(cuts, [(float(no), []), (float(yes), [i])], min(k, 4))
        results = {}
        for sc, starts in cuts:
            spans = list(zip(starts, starts[1:] + [len(words)]))
            heads = [(0.0, [])]
            previous = None
            for a, b in spans:
                heads = combine(
                    heads,
                    [(s, [" ".join(h)]) for s, h in self.heads(w[a:b], k, previous)],
                    k,
                )
                previous = w[a:b]
            for sl, tags in paths:
                fields = []
                for a, b in spans:
                    fields.append(fields_for(words[a:b], tags[a:b]))
                for sh, h in heads:
                    plan = " ; ".join(a + b for a, b in zip(h, fields))
                    score = sc + sl + sh
                    results[plan] = max(score, results.get(plan, -np.inf))
        return heapq.nlargest(k, ((s, p) for p, s in results.items()))


def fields_for(words, tags):
    """Copy source text using offsets into the original message."""
    a, b = 0, len(words)
    fs = ""
    i = a
    while i < b:
        if tags[i] == "O":
            i += 1
            continue
        key = tags[i][2:]
        j = i + 1
        while j < b and tags[j] == "I-" + key:
            j += 1
        if key != "old":
            fs += (
                " | "
                + key
                + ": "
                + words[i].string[words[i].start() : words[j - 1].end()]
            )
        i = j
    return fs
