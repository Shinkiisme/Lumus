"""Whole-request metrics on synthetic calendars. Only Python sees answers.

Default: raw ranks and typed cards after thresholding, before Talk previews.
--book: follow each offered alternative through Talk and checked Book edits on
a copy. Score the resulting changes, including incomplete or rejected plans.
Both modes report strict matches and matches ignoring case/accents in new titles.
"""
import argparse
from collections import Counter
import hashlib
import json
import os
from pathlib import Path
import statistics
import subprocess
import sys
import unicodedata

ROOT = Path(__file__).resolve().parents[2]
NOW = "2027-03-10T14:20:00"


def metrics(rows):
    return dict(n=len(rows), first=sum(r["first"] for r in rows),
                top3=sum(r["top3"] for r in rows), asked=sum(r["asked"] for r in rows),
                writes=sum(r["write"] for r in rows),
                wrong_writes=sum(r["write"] and not r["first"] for r in rows))


def normalized(effects, fold=True):
    merged, other = {}, []
    for e in effects:
        if "id" in e:
            merged.setdefault(e["id"], {}).update(e)
        elif "new" in e and fold:
            new = dict(e["new"])
            raw = unicodedata.normalize("NFD", new["title"].lower().replace("đ", "d"))
            new["title"] = "".join(c for c in raw if not unicodedata.combining(c))
            other.append({"new": new})
        else:
            other.append(e)
    return Counter(json.dumps(e, sort_keys=True) for e in [*merged.values(), *other])


def correct(effects, row, fold=True):
    if row["ask"]:
        return effects == [{"ask": row["ask"]}]
    return any(normalized(effects, fold) == normalized(want, fold) for want in row["ok"])


def effects(card, cal):
    act = card["act"]
    if card["blank"]:
        return [{"ask": {"Target": "target", "Date": "day", "Time": "time",
                         "Change": "what"}[card["blank"]]}]
    if act == "AddTask":
        return [{"new": dict(title=card["text"], date=card["date"],
                             time=card["time"] and card["time"][:5], remind=card["minutes"])}]
    result = []
    for key in card["targets"]:
        before = cal[key]
        change = {"id": key}
        if act in ("MoveLesson", "ChangeExam", "SetDue"):
            assert not card["shift"]
            for field, old in (("date", "date"), ("room", "room"), ("time", "start")):
                value = card[field]
                if field == "time" and value:
                    value = value[:5]
                if value is not None and value != before.get(old):
                    change[field] = value
        elif act == "Delete":
            assert before["kind"] == "task"
            change["delete"] = True
        elif act == "CancelLesson":
            change["off"] = True
        elif act in ("MarkDone", "MarkUndone"):
            change["done"] = act == "MarkDone"
        elif act == "RemindBefore":
            change["remind"] = card["minutes"]
        else:
            return [{"other": act}]
        result.append(change)
    return result or [{"other": act}]


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--binary", required=True, type=Path)
    p.add_argument("--dataset", required=True, type=Path)
    p.add_argument("--out", required=True, type=Path)
    p.add_argument("--split", choices=["dev", "eval"], required=True)
    p.add_argument("--book", action="store_true", help="simulate confirmation of each offered plan")
    args = p.parse_args()
    args.out.mkdir(parents=True, exist_ok=False)
    names = range(1, 6) if args.split == "dev" else range(6, 11)
    data = ROOT / "apps/desktop/src/command/e5/data"
    paths = [args.binary, data / "SHA256SUMS", data / "h1.onnx", data / "h2.onnx"]
    runtime = Path(os.environ["LUMUS_TEST_ORT_DIR"])
    paths.extend(runtime.glob("*onnxruntime*"))
    queries, records = [], []
    for i in names:
        folder = args.dataset / f"t{i:02d}"
        calendar, requests = folder / "calendar.jsonl", folder / "test.jsonl"
        paths.extend([calendar, requests])
        raw = calendar.read_text()
        cal = {t["id"]: t for t in map(json.loads, raw.splitlines())}
        for row in map(json.loads, requests.read_text().splitlines()):
            queries.append(json.dumps(dict(now=NOW, text=row["text"], calendar=raw)))
            records.append((row, cal))
    config = dict(command=sys.argv, seed=None, now=NOW, split=args.split,
                  runtime=str(runtime), out=str(args.out),
                  revision=subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip(),
                  hashes={str(x): digest(x) for x in paths})
    (args.out / "config.json").write_text(json.dumps(config, indent=2))
    test = "edits::tests::comparison::compare_book" if args.book else "command::tests::compare_e5"
    run = subprocess.run([args.binary, test, "--ignored", "--nocapture"],
                         text=True, input="\n".join(queries)+"\n", capture_output=True, check=True)
    outputs = [json.loads(l[7:]) for l in run.stdout.splitlines() if l.startswith("RESULT ")]
    assert len(outputs) == len(records)
    rows = []
    for (row, cal), output in zip(records, outputs, strict=True):
        if any({"show", "free", "sessions"} & e.keys() for e in (row["ok"] or [[]])[0]):
            continue
        ways = (output["effects"] if args.book else
                [[e for c in way for e in effects(c, cal)] for way in output["ways"]])
        assert len(ways) <= 3
        ok = [correct(e, row) for e in ways]
        top = ways[0] if ways else []
        asks = any("ask" in e for e in top)
        writes = (args.book or not asks) and any("new" in e or "id" in e for e in top)
        raw = [correct(e, row, False) for e in output.get("raw", [])]
        strict = [correct(e, row, False) for e in ways]
        rows.append(dict(raw_first=bool(raw and raw[0]), raw_three=any(raw),
                         strict_first=bool(strict and strict[0]), strict_visible=any(strict),
                         first=bool(ok and ok[0]), top3=any(ok), asked=asks or len(ways) > 1,
                         write=writes, choices=len(ways) > 1, blocked=not ways))
    if args.book:
        report = metrics(rows)
        for key in ("choices", "blocked", "strict_first", "strict_visible"):
            report[key] = sum(r[key] for r in rows)
        (args.out / "metrics.json").write_text(json.dumps(report, indent=2))
        print(report)
        return
    times = [o["us"] for o in outputs]
    report = dict(**metrics(rows), choices=sum(r["choices"] for r in rows),
                  blocked=sum(r["blocked"] for r in rows), timed=len(times), first_us=times[0],
                  median_us=statistics.median(times[1:]), p95_us=sorted(times[1:])[int(.95*(len(times)-1))],
                  rss_kib=[outputs[0]["before"], outputs[0]["after"], outputs[-1]["after"]])
    for key in ("raw_first", "raw_three", "strict_first", "strict_visible"):
        report[key] = sum(r[key] for r in rows)
    warm = sorted(times[5:205])
    report.update(warm_median_us=statistics.median(warm), warm_p95_us=warm[189])
    (args.out / "metrics.json").write_text(json.dumps(report, indent=2))
    print(report)


if __name__ == "__main__":
    main()
