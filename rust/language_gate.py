"""Gate a release on independent editorial review of matched saved inputs.

Run ``python3 rust/language_gate.py REVIEWS.jsonl --candidate BUILD_ID
--reference PYTHON_COMMIT --language en --language ja --min-eligible 20``.
Repeat --language for every required story language. Choose the languages and
minimum eligible stories per language before review. Supply one review per
line as a JSON object with these fields:

* candidate, reference: exact Rust build ID and pinned Python revision.
* review_scope: ``independent_holdout``. Review unseen articles outside the
  cases used to develop the candidate. Select the sample independently of
  heuristic flags, then include all reviewed outcomes for required languages.
* reviewer: reviewer identifier. language: reviewed story language in
  lowercase (for example ``en`` or ``zh-hant``).
* url, html_sha256: the exact shared input URL and lowercase digest of the
  saved HTML fed to both parsers. Use identical requested language/fallback
  settings for both runs. An eligible URL or digest can count only once.
* outcome: ``retained``, ``material_loss``, or ``excluded``. Judge material
  reporting against the pinned Python reference and original story. Allow
  incidental omissions and harmless noise. Treat an empty or failed candidate
  as a material loss when the reference contains meaningful reporting.
* note: review rationale, including what the reader misses for a material loss.
* exclusion_reason: present only for excluded rows. Use ``dead_page``,
  ``survey``, ``promotion``, ``dynamic_headline_feed``, or
  ``no_usable_reporting``. Exclude surveys, promotions and feeds only when they
  contain no usable article reporting. Preserve all exclusions in the file.

The gate validates the review record, not the reviewer attestations. Do not use
diagnostic flags or corpus extraction counts as review outcomes. It emits a
JSON report and exits 0 on pass, 1 on failed coverage or quality, and 2 on
invalid input. The 95% threshold applies to eligible stories in each language.
"""

import argparse
from collections import Counter, defaultdict
import json
from pathlib import Path
import re
from urllib.parse import urlsplit


FIELDS = frozenset({
    "candidate", "reference", "review_scope", "reviewer", "language",
    "url", "html_sha256", "outcome", "note",
})
EXCLUSIONS = frozenset({
    "dead_page", "survey", "promotion", "dynamic_headline_feed", "no_usable_reporting",
})
LANGUAGE = re.compile(r"(?!(?:mul|und|zxx)(?:-|$))[a-z]{2,3}(?:-[a-z0-9]{2,8})*")
DIGEST = re.compile(r"[0-9a-f]{64}")
RETENTION_PERCENT = 95


def unique_fields(pairs):
    record = {}
    for key, value in pairs:
        if key in record:
            raise ValueError(f"duplicate JSON field {key!r}")
        record[key] = value
    return record


def validate_review(review, candidate, reference):
    if not isinstance(review, dict):
        raise ValueError("expected a JSON review object")
    required = FIELDS | {"exclusion_reason"} if review.get("outcome") == "excluded" else FIELDS
    if review.keys() != required:
        missing = sorted(required - review.keys())
        unexpected = sorted(review.keys() - required)
        raise ValueError(f"missing fields {missing}, unexpected fields {unexpected}")
    for key, value in review.items():
        if not isinstance(value, str) or not value or value != value.strip():
            raise ValueError(f"{key} must be a nonempty, trimmed string")
    if review["candidate"] != candidate or review["reference"] != reference:
        raise ValueError("review candidate or Python reference does not match this run")
    if review["review_scope"] != "independent_holdout":
        raise ValueError("review_scope must be independent_holdout")
    if not LANGUAGE.fullmatch(review["language"]):
        raise ValueError("language must be a specific lowercase story language")
    if not DIGEST.fullmatch(review["html_sha256"]):
        raise ValueError("html_sha256 must be a lowercase SHA-256 digest")
    url = review["url"]
    parsed = urlsplit(url)
    invalid_character = any(c.isspace() or ord(c) < 32 or c == "\\" for c in url)
    if parsed.scheme not in {"http", "https"} or not parsed.hostname or invalid_character:
        raise ValueError("url must be an absolute HTTP(S) input URL")
    if review["outcome"] not in {"retained", "material_loss", "excluded"}:
        raise ValueError("unknown review outcome")
    if review["outcome"] == "excluded" and review["exclusion_reason"] not in EXCLUSIONS:
        raise ValueError("unknown exclusion reason")


def evaluate(path, candidate, reference, languages, min_eligible):
    outcomes = defaultdict(Counter)
    exclusions = defaultdict(Counter)
    seen = {}
    eligible_urls = {}
    eligible_digests = {}
    with path.open(encoding="utf-8") as reviews:
        for line_number, line in enumerate(reviews, 1):
            try:
                review = json.loads(line, object_pairs_hook=unique_fields)
                validate_review(review, candidate, reference)
                identity = review["url"], review["html_sha256"]
                if identity in seen:
                    raise ValueError(f"duplicate matched input from line {seen[identity]}")
                seen[identity] = line_number
                if review["outcome"] != "excluded":
                    url, digest = identity
                    if url in eligible_urls:
                        raise ValueError(f"duplicate eligible URL from line {eligible_urls[url]}")
                    if digest in eligible_digests:
                        raise ValueError(f"duplicate eligible HTML from line {eligible_digests[digest]}")
                    eligible_urls[url] = eligible_digests[digest] = line_number
            except (ValueError, RecursionError) as error:
                raise ValueError(f"{path}:{line_number}: {error}") from error
            language, outcome = review["language"], review["outcome"]
            outcomes[language][outcome] += 1
            if outcome == "excluded":
                exclusions[language][review["exclusion_reason"]] += 1

    results = {}
    for language in languages:
        counts = outcomes[language]
        retained, material_loss = counts["retained"], counts["material_loss"]
        eligible = retained + material_loss
        failures = []
        if eligible < min_eligible:
            failures.append("insufficient_eligible_reviews")
        if eligible and 100 * retained < RETENTION_PERCENT * eligible:
            failures.append("retention_below_threshold")
        results[language] = {
            "eligible": eligible,
            "retained": retained,
            "material_loss": material_loss,
            "excluded": dict(exclusions[language]),
            "failures": failures,
        }
    return {
        "candidate": candidate,
        "reference": reference,
        "min_eligible_per_language": min_eligible,
        "min_retention_percent": RETENTION_PERCENT,
        "languages": results,
        "pass": all(not result["failures"] for result in results.values()),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("reviews", type=Path)
    parser.add_argument("--candidate", required=True)
    parser.add_argument("--reference", required=True)
    parser.add_argument(
        "--language", action="append", required=True, help="required story language, repeat for each",
    )
    parser.add_argument(
        "--min-eligible", type=int, required=True, help="minimum eligible stories per language",
    )
    args = parser.parse_args()
    if args.min_eligible < 1:
        parser.error("--min-eligible must be positive")
    for value in (args.candidate, args.reference):
        if not value or value != value.strip():
            parser.error("--candidate and --reference must be nonempty, trimmed strings")
    if len(set(args.language)) != len(args.language) or any(
        not LANGUAGE.fullmatch(language) for language in args.language
    ):
        parser.error("--language values must be distinct, specific lowercase story languages")
    try:
        report = evaluate(args.reviews, args.candidate, args.reference, args.language, args.min_eligible)
    except (ValueError, OSError) as error:
        parser.error(str(error))
    print(json.dumps(report, indent=2, sort_keys=True))
    return 0 if report["pass"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
