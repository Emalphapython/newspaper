"""Check reviewed results against the production shadow archives before promotion."""
import argparse
import json
from pathlib import Path
import subprocess
import sys

from language_gate import LANGUAGE, unique_fields

# Include languages identified by reviewers even if the caller requested
# another language or a quiet interval has no matching stories.
REQUIRED = frozenset("af ar az bn cs de el en es fa fr he hi hu id it ja ko no pl pt ru th tr uk ur uz vi zh".split())
REFERENCE = "426c926753534c76cb5a681c6e7fec89212f79d3"


def coverage(indexes, candidate):
    languages = set(REQUIRED)
    evidence = {}
    for index in indexes:
        for _, name in json.loads(index.read_text(encoding="utf-8")):
            path = (index.parent / name).resolve()
            if not path.is_relative_to(index.parent.resolve()):
                raise ValueError("Archive outside the index directory")
            archive = json.loads(path.read_bytes())
            if archive["schema"] != 2:
                raise ValueError("Only paired captures are eligible")
            for row in archive["articles"]:
                language = (row.get("input_language") or "").strip().lower()
                if language and language != "auto":
                    languages.add(language)
                if ((row.get("rust") or {}).get("engine") == candidate
                        and row.get("python_status") in ("ok", "empty")
                        and row.get("status") in ("ok", "empty")
                        and row.get("html_sha256")):
                    key = row.get("input_url") or row["url"], row["html_sha256"]
                    # A retry cannot turn a blank comparison into a retention pass.
                    complete = all((row[k].get("text") or "").strip() for k in ("python", "rust"))
                    evidence[key] = evidence.get(key, True) and complete
    return languages, evidence


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("reviews", type=Path)
    parser.add_argument("--candidate", required=True)
    parser.add_argument("--index", type=Path, action="append", required=True)
    parser.add_argument("--prior-gate", type=Path, action="append", default=[],
                        help="Carry forward language names only from a previous gate report")
    args = parser.parse_args()
    try:
        languages, evidence = coverage(args.index, args.candidate)
        for path in args.prior_gate:
            # A change of engine invalidates old outcomes, never the language list.
            previous = json.loads(path.read_text(encoding="utf-8"), object_pairs_hook=unique_fields)
            names = previous["languages"]
            if not isinstance(names, dict) or not names or not all(LANGUAGE.fullmatch(k) for k in names):
                raise ValueError(f"{path}: expected a nonempty map of story languages")
            languages.update(names)
        for number, line in enumerate(args.reviews.read_text(encoding="utf-8").splitlines(), 1):
            if not line.strip():
                continue
            review = json.loads(line)
            if (review["url"], review["html_sha256"]) not in evidence:
                raise ValueError(f"Review {number} has no comparable capture for this candidate")
            if review["outcome"] == "retained" and not evidence[review["url"], review["html_sha256"]]:
                raise ValueError(f"Review {number} marks an empty comparison as retained")
            languages.add(review["language"])
    except (OSError, ValueError, TypeError, KeyError, AttributeError) as exc:
        parser.error(str(exc))
    command = [sys.executable, str(Path(__file__).with_name("language_gate.py")),
               str(args.reviews), "--candidate", args.candidate, "--reference", REFERENCE,
               "--min-eligible", "20"]
    for language in sorted(languages):
        command.extend(["--language", language])
    return subprocess.run(command, check=False).returncode


if __name__ == "__main__":
    sys.exit(main())
