import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

from release_languages import REQUIRED, REFERENCE


class Promotion(unittest.TestCase):
    def test_actual_language_persists_when_scraper_requested_english(self):
        self.assertIn("af", REQUIRED)

    def test_previously_reviewed_languages_remain_required_in_a_quiet_window(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            previous = root / "previous.json"
            previous.write_text(json.dumps(dict(candidate="earlier", languages={
                "sv": dict(eligible=20, retained=20, failures=[]),
            })))
            index, reviews = root / "index", root / "reviews"
            index.write_text("[]")
            reviews.write_text("")
            result = subprocess.run(
                [sys.executable, str(Path(__file__).with_name("release_languages.py")),
                 str(reviews), "--index", str(index), "--candidate", "current",
                 "--prior-gate", str(previous)], capture_output=True, text=True,
            )
            self.assertEqual(result.returncode, 1, result.stderr)
            report = json.loads(result.stdout)
            for language in ("af", "az", "hi", "sv"):
                row = report["languages"][language]
                self.assertEqual((row["eligible"], row["retained"]), (0, 0))
                self.assertIn("insufficient_eligible_reviews", row["failures"])

    def test_malformed_language_history_cannot_silently_reduce_the_gate(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            index, reviews, previous = root / "index", root / "reviews", root / "prior"
            index.write_text("[]")
            reviews.write_text("")
            for text in ('{"languages": []}', '{"languages": {}}',
                         '{"languages": {"auto": {}}}',
                         '{"languages":{"sv":{}},"languages":{"fi":{}}}'):
                with self.subTest(text=text):
                    previous.write_text(text)
                    result = subprocess.run(
                        [sys.executable, str(Path(__file__).with_name("release_languages.py")),
                         str(reviews), "--index", str(index), "--candidate", "current",
                         "--prior-gate", str(previous)], capture_output=True, text=True,
                    )
                    self.assertEqual(result.returncode, 2)
                    self.assertNotIn("Traceback", result.stderr)

    def test_language_and_provenance(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            index, reviews = root / "index", root / "reviews"
            index.write_text(json.dumps([["2026-12-22", "archive"]]))
            rows, labels = [], []
            for language in sorted(REQUIRED | {"sv"}):
                for number in range(20):
                    url = f"https://example.org/{language}/{number}"
                    sha = hashlib.sha256(url.encode()).hexdigest()
                    rows.append(dict(input_language=language, input_url=url, html_sha256=sha,
                                     python_status="ok", status="ok", python=dict(text="Report"),
                                     rust=dict(text="Report", engine="trial")))
                    labels.append(dict(candidate="trial", reference=REFERENCE, language=language,
                                       review_scope="independent_holdout", reviewer="editor",
                                       url=url, html_sha256=sha, outcome="retained",
                                       note="The full report survived."))

            def run(expected):
                (root / "archive").write_text(json.dumps(dict(schema=2, articles=rows)))
                reviews.write_text("".join(json.dumps(row) + "\n" for row in labels))
                result = subprocess.run([sys.executable, str(Path(__file__).with_name("release_languages.py")),
                                         str(reviews), "--index", str(index), "--candidate", "trial"],
                                        capture_output=True, text=True)
                self.assertEqual(result.returncode, expected, result.stderr)
                if expected != 2:
                    return json.loads(result.stdout)

            self.assertTrue(run(0)["pass"])
            labels[:] = [r for r in labels if r["language"] != "sv"]
            self.assertIn("insufficient_eligible_reviews", run(1)["languages"]["sv"]["failures"])
            rows[0]["rust"]["text"] = ""
            run(2)
            rows[0]["rust"]["engine"] = "unrelated"
            run(2)
