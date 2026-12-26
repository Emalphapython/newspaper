"""Offline regression tests for schema 2 shadow screening."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

from shadow_languages import audit, clean


BODY = "Reporters documented the rising river and interviewed displaced residents."
NOISE = "Subscribe to the newsletter for updates from our award winning newsroom."
HASH = "a" * 64


def article(url="https://example.org/1", python=BODY, rust=BODY, **overrides):
    row = {
        "input_url": url,
        "url": url,
        "input_language": "en",
        "html_sha256": HASH,
        "status": "ok" if rust else "empty",
        "python_status": "ok" if python else "empty",
        "python": {"text": python},
        "rust": {"text": rust, "engine": "test", "language": "en"},
    }
    return {**row, **overrides}


class ShadowScreeningTests(unittest.TestCase):
    def captures(self, *batches, cli=False):
        with tempfile.TemporaryDirectory() as directory:
            folder = Path(directory)
            index = []
            for i, batch in enumerate(batches):
                name = f"archive-{i}.json"
                (folder / name).write_text(
                    json.dumps({"schema": 2, "articles": batch}), encoding="utf-8"
                )
                index.append([f"2026-12-22T00:{i:02}:00Z", name])
            path = folder / "test.index"
            path.write_text(json.dumps(index[::-1]), encoding="utf-8")
            if cli:
                return subprocess.run([sys.executable, Path(__file__).with_name("shadow_languages.py"),
                                       path, "--review"],
                                      check=True, capture_output=True, text=True, timeout=10).stdout
            return list(audit(path))

    def test_error_retry_preserves_comparable_outcome_in_either_order(self):
        success = article(rust="")
        failure = article(status="parse_error")
        for batches, expected_archive in (
            (([success], [failure]), "archive-0.json"),
            (([failure], [success]), "archive-1.json"),
        ):
            with self.subTest(batches=batches):
                [(_, flags, name, _, _)] = self.captures(*batches)
                self.assertEqual(flags, {"python_only", "retry_error"})
                self.assertEqual(name, expected_archive)

    def test_identical_retry_collapses_but_changed_text_remains_visible(self):
        changed = article(python=BODY + " Officials issued evacuation orders.",
                          rust=BODY + " Officials issued evacuation orders.")
        [(_, flags, name, _, _)] = self.captures([article(), article()])
        self.assertEqual(flags, set())
        self.assertEqual(name, "archive-0.json")
        [(_, flags, name, _, _)] = self.captures([article()], [changed], [changed])
        self.assertEqual(flags, {"retry_changed"})
        self.assertEqual(name, "archive-2.json")

    def test_error_and_unavailable_are_excluded_from_repeat_evidence(self):
        rows = [article(url=f"https://example.org/{i}") for i in range(3)]
        rows[1]["status"] = "error"
        rows[2]["rust"] = None
        audited = self.captures(rows)
        self.assertEqual([item[1] for item in audited], [set(), {"error"}, {"error", "unavailable"}])
        self.assertEqual(audited[2][0], ("unavailable", "en"))

    def test_missing_hash_keeps_rows_and_withholds_comparison(self):
        missing = article(rust="")
        del missing["html_sha256"]
        empty = article(rust="", html_sha256="")
        audited = self.captures([missing], [empty])
        self.assertEqual([item[1] for item in audited], [{"missing_html_hash"}] * 2)

    def test_auto_bucket_does_not_assume_rust_language_is_shared(self):
        unknown = article(input_language=None)
        matched = article(input_language="auto")
        matched["python"]["language"] = "en-US"
        disagree = article(input_language="auto")
        disagree["python"]["language"] = "fr"
        audited = self.captures([unknown, matched, disagree])
        self.assertEqual([item[0] for item in audited], [("test", "auto")])
        self.assertEqual(audited[0][1], {"retry_changed", "language_ambiguous"})
        audited = self.captures([matched])
        self.assertEqual(audited[0][1], set())

    def test_superseded_output_cannot_create_repeated_text_signal(self):
        urls = [f"https://example.org/{i}" for i in range(3)]
        first = [article(url=url, python=NOISE, rust=NOISE) for url in urls]
        last = [article(url=urls[0])]
        self.assertEqual([item[1] for item in self.captures(first, last)],
                         [{"retry_changed"}, set(), set()])
        self.assertEqual([item[1] for item in self.captures(first)],
                         [{"python_repeated", "rust_repeated"}] * 3)

    def test_distinct_html_versions_do_not_make_one_url_repeated(self):
        rows = [article(html_sha256=f"{i:064x}") for i in range(3)]
        self.assertEqual([item[1] for item in self.captures(rows)], [set()] * 3)

    def test_review_reports_canonical_row_and_retry_issue(self):
        success = article(rust="")
        failure = article(status="parse_error")
        review, total = self.captures([success], [failure], cli=True).splitlines()
        self.assertEqual(json.loads(review),
                         ["2026-12-22T00:00:00Z", "test", "en", "archive-0.json", 0,
                          ["python_only", "retry_error"]])
        engine, language, flags = total.split(" ", 2)
        self.assertEqual((engine, language), ("test", "en"))
        self.assertEqual(json.loads(flags), {"captures": 1, "python_only": 1, "retry_error": 1})

    def test_repeated_boilerplate_does_not_mask_disjoint_reporting(self):
        shared = "click here " * 60
        left = ("Hospital wards reopened after inspectors found the backup generator operational. "
                "Nurses transferred vulnerable patients upstairs before dawn.")
        right = ("Farmers protested a proposed tariff on imported rice outside the capital. "
                 "Unions called for negotiations with agricultural officials next week.")
        [(_, flags, _, _, _)] = self.captures([article(python=shared + left, rust=shared + right)])
        self.assertIn("low_overlap", flags)

    def test_combining_marks_are_preserved_across_scripts(self):
        for left, right in (("দিন", "দান"), ("की", "का"), ("مُلك", "مِلك"), ("ป่า", "ป้า")):
            with self.subTest(left=left, right=right):
                self.assertNotEqual(clean(left), clean(right))
        self.assertEqual(clean("Cafe\u0301"), clean("Café"))
        self.assertEqual(clean("\u09be\u064f"), "")


if __name__ == "__main__":
    unittest.main()
