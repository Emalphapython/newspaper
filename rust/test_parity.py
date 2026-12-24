"""Checks for the paired benchmark and reviewer denominator."""
from pathlib import Path
import tempfile
import unittest

from rust.parity import compare, load, review


def row(index, body="article", **fields):
    return dict(index=str(index), body=body, title="headline", status="ok", html=f"html{index}",
                date="2026-01-01T08:00:00", lang="en") | fields


class ParityTests(unittest.TestCase):
    def test_fail_closed_on_mismatched_or_duplicate_inputs(self):
        with self.assertRaises(ValueError):
            compare({1: row(1)}, {1: row(1, html="different")})
        with self.assertRaises(ValueError):
            compare({1: row(1)}, {2: row(2)})
        with tempfile.TemporaryDirectory() as directory:
            p = Path(directory) / "results"
            p.write_text("index\thtml\n1\tpage\n1\tpage\n")
            with self.assertRaises(ValueError):
                load(p)

    def test_caller_inputs_must_match_but_retries_can_differ(self):
        saved = {1: row(1, url="digest", requested="zh", attempts="1")}
        for mismatch in [row(1), dict(saved[1], url="other"), dict(saved[1], requested="de")]:
            with self.assertRaises(ValueError):
                compare(saved, {1: mismatch})
        result = compare(saved, {1: dict(saved[1], attempts="2")})
        self.assertEqual(result["attempts"], {"1 -> 2": 1})

    def test_no_credit_for_extra_or_empty_text_or_unreviewed_misses(self):
        old = {i: row(i) for i in range(6)}
        new = dict(old)
        new[1] = row(1, "empty", status="empty")
        new[2] = row(2, "more")
        new[3] = row(3, date="2026-01-01T08:00:01")
        new[4] = row(4, title="other")
        new[5] = row(5, status="error")
        labels = ["same", "missing", "extra", "same", "promo", "uncertain"]
        decisions = {i: dict(body=tag, evidence="fixture", expected=old[i]["body"],
                             actual=new[i]["body"]) for i, tag in enumerate(labels)}
        result = review(old, new, set(old), decisions)
        self.assertEqual(result["eligible"], 5)
        self.assertEqual(result["body_same"], 2)
        self.assertEqual(result["joint_day"], 2)
        self.assertEqual(result["joint_timestamp"], 1)
        self.assertEqual(result["exclusions"], {"promo": 1})
        decisions.pop(5)
        with self.assertRaises(ValueError):
            review(old, new, set(old), decisions)

    def test_retention_does_not_count_empty_references_or_mask_metadata(self):
        old = {i: row(i) for i in range(7)}
        old[0] = row(0, date="")
        old[1] = row(1, status="empty", body="")
        new = dict(old)
        new[1] = row(1)
        new[2] = row(2, "longer")
        new[3] = row(3, lang="de")
        new[4] = row(4, status="empty", body="")
        new[5] = row(5, date="2026-01-01T09:00:00")
        tags = ["same", "extra", "extra", "same", "uncertain", "same", "dynamic"]
        labels = {i: dict(body=tag, evidence="fixture", expected=old[i]["body"],
                          actual=new[i]["body"]) for i, tag in enumerate(tags)}
        result = review(old, new, set(old), labels)
        self.assertEqual(result["eligible"], 6)
        self.assertEqual(result["joint_all"], 1)
        self.assertEqual(result["joint_both_dates_absent"], 1)
        self.assertEqual(result["reference_nonempty"], 5)
        self.assertEqual(result["retained_body"], 4)
        self.assertEqual(result["retained_title_day"], 4)
        self.assertEqual(result["retained_all"], 2)

    def test_stale_decisions_and_unsupported_exclusions(self):
        old = {1: row(1)}
        for field, value in (("actual","other"), ("evidence",""), ("body","paywall")):
            label = dict(expected="article", actual="article", body="same", evidence="review")
            label[field] = value
            with self.assertRaises(ValueError):
                review(old, old, {1}, {1: label})
