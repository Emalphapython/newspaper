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
