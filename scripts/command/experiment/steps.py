"""Learn which calendar objects a sequence of actions can refer to."""

import math
from collections import Counter
from functools import lru_cache

from bench import same
from ranker import features, words


def prefixes(plan):
    steps = plan.split(" ; ")
    return [" ; ".join(steps[: i + 1]) for i in range(len(steps))]


def linked_beams(calendar, beams):
    """Offer an additional reading for an unambiguous fragment of a calendar name."""
    names = {}
    for source, slot in (("course", "course"), ("title", "item"), ("name", "label")):
        for item in calendar:
            name = item.get(source)
            if not name or any(c in name for c in "|;\r\n"):
                continue
            names.setdefault(slot, {})[name] = words(name)

    @lru_cache(None)
    def resolve(key, text):
        query = words(text)
        if not query or not any(t.isalpha() and len(t) > 1 for t in query):
            return None
        found = []
        for name, tokens in names.get(key, {}).items():
            if tokens == query:
                return None
            initials = "".join(w[0] for w in tokens)
            acronym = key != "item" and len(tokens) > 1 and query == [initials]
            if acronym or any(
                tokens[i : i + len(query)] == query
                for i in range(len(tokens) - len(query) + 1)
            ):
                found.append(name)
        return found[0] if len(found) == 1 else None

    @lru_cache(None)
    def bind(step):
        head, *fields = step.split(" | ")
        if any(f.startswith("x") for f in fields) or set(head.split()) & {
            "all",
            "onward",
            "it",
            "none",
            "cannot",
            "delete",
        }:
            return step
        for i, field in enumerate(fields):
            key, _, text = field.partition(": ")
            if key in names:
                match = resolve(key, text)
                if match:
                    fields[i] = key + ": " + match
        return " | ".join([head, *fields])

    results = []
    for beam in beams:
        extra = {}
        known = {p for _, p in beam}
        for score, plan in beam:
            linked = " ; ".join(map(bind, plan.split(" ; ")))
            if linked not in known:
                extra.setdefault(linked, score - 1)
        results.append([*beam, *[(v, p) for p, v in extra.items()]])
    return results


def subset(partial, final):
    """Training only. A partial edit can mention fewer fields on the same ID."""
    remaining = list(final)
    for change in partial:

        def matches(target, change=change):
            if "id" in change:
                return change.items() <= target.items()
            if "new" in change and "new" in target:
                return all(
                    target["new"].get(k) == v
                    for k, v in change["new"].items()
                    if v is not None
                )
            return same(change, target, True)

        match = next((x for x in remaining if matches(x)), None)
        if match is None:
            return False
        remaining.remove(match)
    return bool(partial)


def step_features(text, calendar, beams, previews):
    """Score each prefix independently. Never splice effects into a prediction."""
    objects = {x["id"]: x for x in calendar}
    evidence = Counter()
    for beam in beams:
        z = sum(math.exp(s - beam[0][0]) for s, _ in beam)
        for score, plan in beam:
            for i, step in enumerate(plan.split(" ; ")):
                evidence[i, step] += math.exp(score - beam[0][0]) / z / len(beams)

    @lru_cache(None)
    def local(prefix):
        path = prefixes(prefix)
        step = prefix.split(" ; ")[-1]
        head, *fields = step.split(" | ")
        previous = previews[path[-2]] if len(path) > 1 else []
        current = previews[prefix]

        def targets(effects):
            return {
                i
                for v in effects
                for i in ([v["id"]] if "id" in v else v.get("show", []))
            }

        prior = targets(previous)
        ids = targets([v for v in current if v not in previous])
        mentions = {
            w
            for field in fields
            if field.partition(": ")[0] in {"course", "item", "label"}
            for w in words(field.partition(": ")[2])
        }
        names = {
            w
            for i in ids
            for key in ("title", "name", "course")
            for w in words(objects[i].get(key) or "")
        }
        kind = set(head.split()) & {"lesson", "exam", "task", "deadline"}
        return {
            "local.support": evidence[len(path) - 1, step],
            "local.failed": any("ask" in e for e in current),
            "local.hit": len(mentions & names) / max(len(mentions), 1),
            "local.miss": len(mentions - names) / max(len(mentions), 1),
            "local.kind_mismatch": bool(kind)
            and any(objects[i]["kind"] not in kind for i in ids),
            "local.unbound": bool(mentions) and not ids,
            "local.reference": "it" in head.split() and bool(prior & ids),
            "local.changed_object": bool(prior and ids and not prior & ids),
            "local.no_effect": previous == current,
        }

    for plan, f in features(text, calendar, beams, previews):
        path = prefixes(plan)
        for prefix in path:
            for k, v in local(prefix).items():
                f[k] = f.get(k, 0) + v / len(path)
        yield plan, f


def prefix_rows(text, calendar, beams, previews, row):
    """Extra supervision from consistent intermediate previews in the training data."""
    if row["ask"] or not any(row["ok"]):
        return
    for pos in (0, 1):
        # A low-ranked speculative split alone is not evidence of a second action.
        if not any(len(prefixes(beam[0][1])) > pos + 1 for beam in beams):
            continue
        prefix_beams = []
        for beam in beams:
            seen = set()
            options = []
            for score, p in beam:
                path = prefixes(p)
                if pos + 1 < len(path) and path[pos] not in seen:
                    seen.add(path[pos])
                    options.append((score, path[pos]))
            if not options:
                break
            prefix_beams.append(options)
        if len(prefix_beams) != len(beams):
            continue
        fs = list(step_features(text, calendar, prefix_beams, previews))
        valid = [
            previews[p] for p, _ in fs if any(subset(previews[p], e) for e in row["ok"])
        ]
        if valid:
            yield fs, previews, {"ask": None, "ok": valid}
