"""Compare benchmark JSON without normalizing the exact-match criterion.

Usage: python rust/body_audit.py reference.json before.json after.json
The reference is a compatibility target, not an editorial quality label.
"""
import argparse
from collections import Counter
import json
from pathlib import Path


def classify(expected, actual):
    if expected == actual:
        return "exact"
    if not actual:
        return "newly empty vs reference"
    if not expected:
        return "extra vs empty reference"
    # Whitespace removal is diagnostic only. Preserve punctuation and case.
    left = "".join(expected.split())
    right = "".join(actual.split())
    if left == right:
        return "spacing or boundaries"
    if right in left:
        return "missing at edges"
    if left in right:
        return "extra at edges"
    return "other"


def paragraphs(text):
    return Counter(p for p in text.split("\n\n") if p)


def summarize(reference, results):
    kinds = Counter()
    overlap = expected_count = actual_count = 0
    for name, (_, expected, _) in reference.items():
        actual = results[name][1]
        kinds[classify(expected, actual)] += 1
        left, right = paragraphs(expected), paragraphs(actual)
        overlap += sum((left & right).values())
        expected_count += sum(left.values())
        actual_count += sum(right.values())
    return {"bodies": dict(kinds), "exact_paragraphs": overlap,
            "reference_paragraphs": expected_count, "output_paragraphs": actual_count}


def audit(reference, before, after):
    if not reference or not reference.keys() == before.keys() == after.keys():
        raise ValueError("Expected three nonempty results for the same fixture set")
    report = {"before": summarize(reference, before), "after": summarize(reference, after)}
    for field, i in (("titles", 0), ("bodies", 1), ("dates", 2)):
        old = {k for k in reference if reference[k][i] == before[k][i]}
        new = {k for k in reference if reference[k][i] == after[k][i]}
        report[field] = {"gained": sorted(new - old), "lost": sorted(old - new)}
    report["changed_retry_decision"] = sorted(
        k for k in reference if bool(before[k][1]) != bool(after[k][1])
    )
    report["lost_matching_paragraphs"] = {}
    for k in sorted(reference):
        previous = paragraphs(before[k][1]) & paragraphs(reference[k][1])
        lost = previous - paragraphs(after[k][1])
        if lost:
            report["lost_matching_paragraphs"][k] = sum(lost.values())
    return report


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("reference", "before", "after"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    rows = [json.loads(path.read_text(encoding="utf-8"))
            for path in (args.reference, args.before, args.after)]
    print(json.dumps(audit(*rows), indent=2))
