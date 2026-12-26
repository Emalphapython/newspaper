"""Score identical-input compare_corpus.py TSVs and a prespecified review sample.

Raw output hashes measure exact agreement only. The optional decision ledger is
bound to both reviewed body digests. The caller uses the publication day for
output and may use the time for filtering, so both are reported.
"""
import argparse
from collections import Counter
import csv
import json
from pathlib import Path


def load(path):
    rows = {}
    with path.open(encoding="utf-8", newline="") as src:
        for row in csv.DictReader(src, delimiter="\t"):
            key = int(row["index"])
            if key in rows:
                raise ValueError(f"Duplicate index {key} in {path}")
            rows[key] = row
    if not rows:
        raise ValueError(f"No rows in {path}")
    return rows


def compare(old, new):
    if not old or old.keys() != new.keys():
        raise ValueError("Runs require identical nonempty sets of indices")
    statuses = Counter()
    attempts = Counter()
    exact = Counter()
    for key, a in old.items():
        b = new[key]
        if "requested" in a or "requested" in b:
            for field in ("url", "requested"):
                if not a.get(field) or a[field] != b.get(field):
                    raise ValueError(f"{field} mismatch at {key}")
            if any(row.get("attempts") not in ("1", "2") for row in (a, b)):
                raise ValueError(f"Invalid attempt count at {key}")
            attempts[f"{a['attempts']} -> {b['attempts']}"] += 1
        if not a["html"] or a["html"] != b["html"]:
            raise ValueError(f"HTML mismatch at {key}")
        statuses[f"{a['status']} -> {b['status']}"] += 1
        if a["status"] != "ok":
            continue
        exact["reference_nonempty"] += 1
        for field in ("title", "body", "date", "lang"):
            exact[field] += int(a[field] == b[field] and b["status"] == "ok")
        if b["status"] == "ok" and a["title"] == b["title"]:
            exact["title_and_day"] += int(a["date"][:10] == b["date"][:10])
            exact["all_fields"] += int(all(a[k] == b[k] for k in ("body", "date", "lang")))
    result = dict(total=len(old), statuses=statuses, exact=exact)
    if attempts:
        result["attempts"] = attempts
    return result


def review(old, new, sample, decisions):
    if not sample or sample != decisions.keys() or not sample <= old.keys():
        raise ValueError("Review must cover every sampled index once")
    excluded = Counter()
    scored = Counter(eligible=0, body_same=0, joint_day=0, joint_timestamp=0,
                     joint_all=0, joint_both_dates_absent=0, reference_nonempty=0,
                     retained_body=0, retained_title_day=0, retained_all=0)
    for key in sample:
        a, b, label = old[key], new[key], decisions[key]
        if a["body"] != label["expected"] or b["body"] != label["actual"]:
            raise ValueError(f"Review applies to different output at {key}")
        if not label["evidence"].strip():
            raise ValueError(f"Missing review evidence at {key}")
        verdict = label["body"]
        if verdict in ("dead", "promo", "dynamic"):
            excluded[verdict] += 1
            continue
        if verdict not in ("same", "extra", "missing", "different", "uncertain"):
            raise ValueError(f"Unknown review decision at {key}")
        scored["eligible"] += 1
        scored[verdict] += 1
        scored["reference_nonempty"] += int(a["status"] == "ok")
        if verdict not in ("same", "extra") or a["status"] != "ok" or b["status"] != "ok":
            continue
        same_title = a["title"] == b["title"]
        same_day = same_title and a["date"][:10] == b["date"][:10]
        same_time = same_title and a["date"] == b["date"]
        same_fields = same_time and a["lang"] == b["lang"]
        scored["retained_body"] += 1
        scored["retained_title_day"] += int(same_day)
        scored["retained_all"] += int(same_fields)
        if verdict == "same":
            scored["body_same"] += 1
            scored["joint_day"] += int(same_day)
            scored["joint_timestamp"] += int(same_time)
            scored["joint_all"] += int(same_fields)
            scored["joint_both_dates_absent"] += int(same_fields and not a["date"])
    return dict(scored, exclusions=excluded, sample=len(sample))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("reference", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("--review", nargs=2, type=Path, metavar=("SAMPLE_IDS", "DECISIONS"))
    args = parser.parse_args()
    old, new = load(args.reference), load(args.candidate)
    result = compare(old, new)
    if args.review:
        sample, ledger = args.review
        ids = list(map(int, sample.read_text().splitlines()))
        if len(ids) != len(set(ids)):
            parser.error("Sample contains repeated indices")
        result["review"] = review(old, new, set(ids), load(ledger))
    print(json.dumps(result, indent=2, sort_keys=True))
