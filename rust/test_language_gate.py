"""Offline release gate tests using synthetic editorial decisions."""

import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest


SCRIPT = Path(__file__).with_name("language_gate.py").resolve()
REFERENCE = "426c926753534c76cb5a681c6e7fec89212f79d3"


def review(index, language="en", **changes):
    return {
        "candidate": "candidate-build",
        "reference": REFERENCE,
        "review_scope": "independent_holdout",
        "reviewer": "editor",
        "language": language,
        "url": f"https://example.com/news/{index}",
        "html_sha256": hashlib.sha256(f"<p>Story {index}</p>".encode()).hexdigest(),
        "outcome": "retained",
        "note": "The main reporting matches the pinned reference.",
        **changes,
    }


class LanguageGateTests(unittest.TestCase):
    def gate(self, rows, minimum=1, languages=("en", "ja")):
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp) / "reviews.jsonl"
            path.write_text("".join(f"{row if isinstance(row, str) else json.dumps(row)}\n" for row in rows))
            command = [sys.executable, SCRIPT, path, "--candidate", "candidate-build",
                       "--reference", REFERENCE, "--min-eligible", str(minimum)]
            for language in languages:
                command.extend(["--language", language])
            return subprocess.run(command, text=True, capture_output=True, timeout=10)

    def test_exact_threshold_passes_excluding_dead_page(self):
        rows = [review(i) for i in range(20)] + [review(i, "ja") for i in range(20, 40)]
        rows[39].update(outcome="material_loss", note="The closing quote describes the proposed funding cut.")
        rows.append(review(40, "ja", outcome="excluded", exclusion_reason="dead_page", note="Saved 404 page."))
        result = self.gate(rows, minimum=20)
        self.assertEqual(result.returncode, 0, result.stderr)
        japanese = json.loads(result.stdout)["languages"]["ja"]
        self.assertEqual((japanese["eligible"], japanese["retained"]), (20, 19))
        self.assertEqual(japanese["excluded"], {"dead_page": 1})

    def test_high_volume_language_cannot_mask_low_retention(self):
        rows = [review(i) for i in range(20)]
        rows.extend(review(i, "ja") for i in range(20, 39))
        rows[38].update(outcome="material_loss", note="The reporting about the airport closure is absent.")
        result = self.gate(rows)
        self.assertEqual(result.returncode, 1, result.stderr)
        languages = json.loads(result.stdout)["languages"]
        self.assertEqual(languages["en"]["failures"], [])
        self.assertEqual(languages["ja"]["failures"], ["retention_below_threshold"])

    def test_empty_file_missing_language_and_exclusions_cannot_pass(self):
        result = self.gate([])
        self.assertEqual(result.returncode, 1, result.stderr)
        self.assertFalse(json.loads(result.stdout)["pass"])
        result = self.gate([review(1), review(2, outcome="excluded", exclusion_reason="survey")], minimum=2)
        self.assertEqual(result.returncode, 1, result.stderr)
        languages = json.loads(result.stdout)["languages"]
        self.assertEqual(languages["en"]["eligible"], 1)
        self.assertEqual(languages["ja"]["eligible"], 0)
        for stats in languages.values():
            self.assertEqual(stats["failures"], ["insufficient_eligible_reviews"])

    def test_repeated_matched_inputs_urls_and_digests_are_rejected(self):
        first, second = review(1), review(2, "ja")
        cases = [(dict(first, language="ja"), "duplicate matched input"),
                 (dict(second, url=first["url"]), "duplicate eligible URL"),
                 (dict(second, html_sha256=first["html_sha256"]), "duplicate eligible HTML")]
        for repeated, message in cases:
            with self.subTest(message=message):
                result = self.gate([first, repeated])
                self.assertEqual(result.returncode, 2)
                self.assertIn(":2:", result.stderr)
                self.assertIn(message, result.stderr)

    def test_rejects_malformed_or_unscoped_evidence(self):
        cases = ["{", '"a string"', '{"note":"a","note":"b"}',
                 review(1, outcome="ok"), review(1, review_scope="parser_development"),
                 review(1, candidate="old"), review(1, reference="other"), review(1, note=" "),
                 review(1, html_sha256="bad"), review(1, url="/relative"), review(1, "und"),
                 review(1, outcome="excluded"), review(1, outcome="excluded", exclusion_reason="low_overlap"),
                 review(1, exclusion_reason="promotion")]
        for malformed in cases:
            with self.subTest(malformed=malformed):
                result = self.gate([malformed])
                self.assertEqual(result.returncode, 2, result.stdout)
                self.assertEqual(result.stdout, "")
                self.assertIn(":1:", result.stderr)

    def test_invalid_coverage_requirements_are_rejected(self):
        cases = ({"minimum": 0}, {"languages": ()}, {"languages": ("en", "en")}, {"languages": ("auto",)})
        for options in cases:
            with self.subTest(options=options):
                self.assertEqual(self.gate([], **options).returncode, 2)


if __name__ == "__main__":
    unittest.main()
