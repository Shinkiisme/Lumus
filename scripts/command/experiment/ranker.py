"""Learn a linear utility over proposals. Runtime needs only the compact reader."""

import json
import math
import re
import unicodedata
from collections import Counter

from bench import card, prefer_simple


def words(t):
    s = unicodedata.normalize("NFD", t.lower().replace("đ", "d"))
    return re.findall(r"\w+", "".join(c for c in s if unicodedata.category(c) != "Mn"))


def effect_key(e):
    return tuple(
        sorted(
            json.dumps(
                {**x, "show": sorted(set(x["show"]))} if "show" in x else x,
                sort_keys=True,
            )
            for x in e
        )
    )


def features(text, calendar, beams, previews):
    """Only structural, numerical and match statistics. Never encode names or IDs."""
    plans = list(dict.fromkeys(p for b in beams for _, p in b))
    keys = {p: effect_key(previews[p]) for p in plans}
    evidence = []
    for beam in beams:
        gap = {p: float(s - beam[0][0]) for s, p in beam}
        mass = Counter()
        best = {}
        for p, g in gap.items():
            mass[keys[p]] += math.exp(g)
            best.setdefault(keys[p], g)
        evidence.append((gap, best, mass, sum(mass.values())))
    qw = set(words(text))
    numbers = Counter(re.findall(r"\d+", text))
    names = {}
    for x in calendar:
        for k in ("course", "title"):
            if x.get(k) and x[k] not in names:
                names[x[k]] = set(words(x[k]))
    mentioned = set()
    for tokens in names.values():
        if tokens and tokens <= qw:
            mentioned.update(tokens)
    targets = {x["id"]: x for x in calendar}
    # The incumbent is the earlier deterministic policy on the first beam.
    primary = beams[0]
    base = prefer_simple(primary, [previews[p] for _, p in primary])
    counts = Counter(keys.values())
    for p in plans:
        e = previews[p]
        f = Counter()
        for j, (gap, best, mass, total) in enumerate(evidence):
            g = gap.get(p, -10)
            b = best.get(keys[p], -10)
            for k, v in {
                "gap": max(-10, g),
                "best": max(-10, b),
                "top": g == 0,
                "agrees": b == 0,
                "seen": p in gap,
                "prob": mass[keys[p]] / total,
            }.items():
                f[f"b{j}.{k}"] = float(v)
        f["support"] = counts[keys[p]] / len(plans)
        f["none"] = not e
        f["ask"] = any("ask" in v for v in e)
        f["write"] = card(e)
        f["empty"] = any(x.get("show") == [] for x in e)
        touched = {
            i for a in e for i in ([a["id"]] if "id" in a else a.get("show", []))
        }
        f["size"] = math.log1p(len(touched))
        f["many"] = len(touched) > 1
        outputs = {k for v in e for k in v if k != "id"}
        f["outputs"] = len(outputs)
        referred = set()
        for idx in touched:
            obj = targets[idx]
            for k in ("course", "title"):
                if obj.get(k):
                    referred.update(names[obj[k]])
        f["hit"] = len(qw & referred)
        f["miss"] = len(mentioned - referred)
        slots = []
        entities = set()
        for step in p.split(" ; "):
            head, *fields = step.split(" | ")
            op, *mods = head.split()
            f["steps"] += 1
            f["op." + op] += 1
            for m in mods:
                f["mod." + m] += 1
            if not fields:
                f["bare"] += 1
            seen = set()
            for field in fields:
                k, _, v = field.partition(": ")
                tokens = set(words(v))
                f["slot." + k] += 1
                f["repeated"] += k in seen
                seen.add(k)
                slots.append(v)
                if k.lstrip("x") in ("course", "item"):
                    entities.update(tokens)
                    f["match"] += max(
                        (
                            len(tokens & n) / max(1, len(tokens | n))
                            for n in names.values()
                        ),
                        default=0,
                    )
                if k in ("room", "time", "day", "before"):
                    f["numeric." + k] += bool(re.search(r"\d", v))
                    f["copied." + k] += (
                        k in outputs
                        or (k == "day" and "date" in outputs)
                        or (k == "before" and "remind" in outputs)
                    )
        f["unassigned"] = len(mentioned - entities)
        f["assigned"] = len(entities & mentioned)
        f["nslots"] = len(slots)
        f["covered"] = sum(len(words(s)) for s in slots)
        f["missing_digits"] = sum(
            (numbers - Counter(re.findall(r"\d+", " ".join(slots)))).values()
        )
        f["same"] = effect_key(base) == keys[p]
        f["promote"] = not card(base) and card(e)
        f["reject"] = card(base) and not card(e)
        f["unused"] = (
            sum(
                f["slot." + k] - f["copied." + k]
                for k in ("room", "time", "day", "before")
            )
            if card(e) and not f["op.add"]
            else 0
        )
        f["distance"] = abs(f["steps"] - 1) + f["mod.onward"]
        yield p, dict(f)


def choose(weights, readings):
    """Choose one complete plan. Never splice edits from separate previews."""

    def score(pair):
        return sum(weights.get(k, 0) * v for k, v in pair[1].items())

    return max(readings, key=score)[0]
