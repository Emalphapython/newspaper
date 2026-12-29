"""Synthetic evidence only. No captured pages or parser dependencies required."""
from collections import Counter
from contextlib import redirect_stdout
import gzip
import hashlib
import io
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

import story_review

from story_review import REFERENCE, REQUIRED, Visible, failures, metrics


SCRIPT = Path(__file__).with_name("story_review.py")


def lead(i):
    return f"The river rose by 3 metres at station {i}."


def detail(i):
    return f"School district {i} closed Monday."


LEAD = lead(1)
DETAIL = detail(1)
EXTRA = "Oil prices rose."
SECRET = "This line is hidden."


def pair(i):
    html = (f"<script>{SECRET}</script><div hidden>{SECRET}</div>"
            f"<article><h1>Flood at station {i}</h1><p>The <b>river</b> rose by 3 metres at station {i}.</p>"
            f"<p>{detail(i)}</p></article>")
    return dict(id=str(i), reference=REFERENCE, input_url=f"https://example.org/{i}", input_language="en",
                html=html, html_sha256=hashlib.sha256(html.encode()).hexdigest(),
                python_status="ok", status="ok", python=dict(text=f"{lead(i)} {detail(i)}"),
                rust=dict(engine="trial", text=f"{lead(i)} {EXTRA}"))


def write(path, rows):
    path.write_text("".join(json.dumps(item) + "\n" for item in rows), encoding="utf-8")
    return path


def read(path):
    return [json.loads(line) for line in path.read_text(encoding="utf-8").splitlines()]


class Review(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        self.run_dir = self.root / "run"
        self.pairs = self.root / "pairs"
        self.facts = self.root / "facts"

    def cli(self, *args, expected=0):
        proc = subprocess.run([sys.executable, SCRIPT, *args], capture_output=True, text=True, timeout=10)
        self.assertEqual(proc.returncode, expected, proc.stderr + proc.stdout)
        self.assertNotIn("Traceback", proc.stderr)
        return proc.stderr if expected == 2 else proc.stdout

    def prepare(self, rows, *more, expected=0):
        return self.cli("prepare", write(self.pairs, rows), self.run_dir, "--candidate", "trial",
                        "--scope", "independent_holdout", *more, expected=expected)

    def labels(self, rows):
        self.prepare(rows)
        self.sources = read(self.run_dir / "sources.jsonl")
        return [dict(id=s["id"], html_sha256=s["html_sha256"], analyst="source", language="en",
                     story=f"Flood at station {s['id']}", facts=[
                         dict(fact="Depth", quote=lead(s["id"]), severity="critical"),
                         dict(fact="Closures", quote=detail(s["id"]), severity="material")])
                for s in self.sources]

    def blind(self, facts):
        self.cli("blind", self.run_dir, write(self.facts, facts))
        self.packets = read(self.run_dir / "blind.jsonl")

    def review(self, reviewer):
        rows = []
        for packet in self.packets:
            result = dict(id=packet["id"], token=packet["token"], reviewer=reviewer)
            for side in ("A", "B"):
                text = packet[side]["text"]
                result[side] = dict(identity="target" if text else "empty",
                                    hits=[f["quote"] if f["quote"] in text else None for f in packet["facts"]],
                                    noise="harmful" if EXTRA in text else "clean",
                                    intrusions=[EXTRA] if EXTRA in text else [], note="Assessed the flood.")
            rows.append(result)
        return rows

    def score(self, *more, expected=1):
        output = self.cli("score", self.run_dir, self.root / "one", self.root / "two",
                          *more, expected=expected)
        return output if expected == 2 else json.loads(output)

    def pinned_score(self, *extra):
        # Mock only the local object store. The real pin check and both gates must run.
        files = (f"newspaper3k @ git+https://github.com/Emalphapython/newspaper.git@{REFERENCE}\n",
                 'json!({"engine":"trial"})')
        cli = [str(SCRIPT), "score", str(self.run_dir), str(self.root / "one"), str(self.root / "two"),
               "--caller-repo", str(self.root), "--caller-commit", "a" * 40, *map(str, extra)]
        with patch.object(story_review, "caller_files", return_value=files), patch.object(sys, "argv", cli):
            stdout = io.StringIO()
            with redirect_stdout(stdout):
                rc = story_review.main()
        result = json.loads(stdout.getvalue())
        self.assertEqual(rc, int(not result["pass"]))
        return result

    def both_reviews(self):
        for name in ("one", "two"):
            write(self.root / name, self.review(name))

    def release(self, pairs, labels):
        archive = self.root / "archive"
        archive.write_text(json.dumps(dict(schema=2, articles=pairs)))
        index = self.root / "index"
        index.write_text(json.dumps([["2026-12-27", "archive"]]))
        reviews = []
        for item, label in zip(pairs, labels):
            if item["python_status"] != "ok" and "exclusion_reason" not in label:
                continue
            row = dict(url=item["input_url"], html_sha256=item["html_sha256"],
                       language=label["language"], candidate="trial", reference=REFERENCE,
                       review_scope="independent_holdout", reviewer="editor", note="Checked the details.",
                       outcome="retained" if detail(item["id"]) in item["rust"]["text"] else "material_loss")
            if "exclusion_reason" in label:
                row.update(outcome="excluded", exclusion_reason=label["exclusion_reason"])
            reviews.append(row)
        return "--index", index, "--release-reviews", write(self.root / "release", reviews)

    def test_blinding_scores_exclusions_and_missing_languages(self):
        labels = self.labels([pair(1), pair(2)])
        self.assertIn(LEAD, self.sources[0]["text"])
        self.assertNotIn(SECRET, self.sources[0]["text"])
        self.assertNotIn(EXTRA, str(self.sources))
        self.assertNotIn("python", str(self.sources))
        del labels[1]["facts"], labels[1]["story"]
        labels[1].update(exclusion_reason="survey", note="Questionnaire only.", original_checked=True)
        self.blind(labels)
        self.assertEqual(len(self.packets), 1)
        self.assertNotIn("trial", str(self.packets))
        self.assertNotIn("python", str(self.packets))
        self.both_reviews()
        report = self.score()
        self.assertEqual(report["sample"], 2)
        self.assertFalse(report["pass"])
        english = report["languages"]["en"]
        self.assertEqual(english["excluded"], {"survey": 1})
        self.assertEqual(english["eligible"], 1)
        self.assertEqual(english["python"]["f2"], 1)
        for metric in ("precision", "recall", "f2"):
            self.assertEqual(english["rust"][metric], 0.5)
        self.assertEqual(english["rust"]["retained"], 0)
        self.assertEqual(report["languages"]["ja"]["eligible"], 0)

    def test_disagreement_needs_a_distinct_adjudicator(self):
        self.blind(self.labels([pair(1)]))
        write(self.root / "one", self.review("one"))
        other = self.review("two")
        other[0]["A"]["hits"][0] = None
        write(self.root / "two", other)
        self.assertEqual(self.score()["unresolved"], ["1"])
        third = self.root / "third"
        for invalid in ("source", "two"):
            self.score("--adjudications", write(third, self.review(invalid)), expected=2)
        report = self.score("--adjudications", write(third, self.review("three")))
        self.assertEqual(report["unresolved"], [])
        self.assertEqual(report["languages"]["en"]["rust"]["critical_losses"], 0)

    def test_complete_holdout_passes_at_95_percent_then_a_quiet_language_holds_it(self):
        languages = sorted(REQUIRED) * 20
        pairs = [pair(i) for i in range(len(languages))]
        for i, item in enumerate(pairs):
            item["rust"]["text"] = lead(i) if i < len(REQUIRED) else f"{lead(i)} {detail(i)}"
        labels = self.labels(pairs)
        for row, language in zip(labels, languages):
            row["language"] = language
        self.blind(labels)
        self.both_reviews()
        standalone = self.score()
        self.assertFalse(standalone["pass"])
        self.assertIn("paired_gate_required", standalone["blockers"])
        release_args = self.release(pairs, labels)
        self.assertIn("caller_pin_required", self.score(*release_args)["blockers"])
        report = self.pinned_score(*release_args)
        self.assertTrue(report["paired_gate"]["pass"])
        self.assertTrue(report["pass"])
        self.assertEqual(report["blockers"], [])
        self.assertEqual(report["languages"]["ja"]["rust"]["retention_rate"], .95)
        prior = self.root / "prior"
        prior.write_text('{"languages":{"sv":{}}}')
        held = self.score(*release_args, "--prior-gate", prior)
        self.assertIn("insufficient_eligible_reviews", held["languages"]["sv"]["failures"])
        self.assertFalse(held["paired_gate"]["pass"])
        archive = self.root / "archive"
        captures = json.loads(archive.read_text())
        captures["articles"].append(dict(pair(900), input_language="sv"))
        archive.write_text(json.dumps(captures))
        self.assertIn("sv", self.score(*release_args)["languages"])

    def test_double_miss_blocks_source_quality_even_with_enough_paired_reviews(self):
        pairs = [pair(i) for i in range(22)]
        for item in pairs:
            item["rust"]["text"] = item["python"]["text"]
        for item in pairs[-2:]:
            item.update(python_status="empty", python=dict(text=""))
        pairs[-1].update(status="empty", rust=dict(engine="trial", text=""))
        labels = self.labels(pairs)
        self.blind(labels)
        self.both_reviews()
        stats = self.score(*self.release(pairs, labels))["languages"]["en"]
        self.assertEqual(stats["eligible"], 20)
        self.assertEqual(stats["source_eligible"], 22)
        self.assertEqual(stats["paired_rust"]["retained"], 20)
        self.assertEqual(stats["rust"]["retained"], 21)
        self.assertEqual(stats["rust"]["critical_losses"], 1)
        self.assertEqual(stats["recovered"], 1)
        self.assertEqual(stats["paired_failures"], [])
        self.assertIn("critical_loss", stats["source_failures"])
        self.assertIn("identity_below_threshold", stats["failures"])

    def test_noncritical_double_misses_reduce_reporting(self):
        items = [pair(i) for i in range(23)]
        for item in items:
            item["rust"]["text"] = item["python"]["text"]
        for item in items[-3:]:
            item.update(python_status="empty", status="empty", python=dict(text=""),
                        rust=dict(engine="trial", text=""))
        labels = self.labels(items)
        for row in labels:
            row["facts"][0]["severity"] = "material"
        self.blind(labels)
        self.both_reviews()
        stats = self.score()["languages"]["en"]
        self.assertEqual(stats["rust"]["retention_rate"], 20/23)
        self.assertEqual(stats["rust"]["critical_losses"], 0)
        self.assertIn("retention_below_threshold", stats["failures"])

    def test_paired_editor_must_be_distinct_even_from_adjudicator(self):
        pairs = [pair(1)]
        labels = self.labels(pairs)
        self.blind(labels)
        self.both_reviews()
        disputed = self.review("two")
        disputed[0]["A"]["hits"][0] = None
        write(self.root / "two", disputed)
        tie = write(self.root / "tie", self.review("three"))
        args = self.release(pairs, labels)
        for role in ("ONE", "Two", "three", "SOURCE"):
            with self.subTest(role=role):
                ledger, = read(args[-1])
                write(args[-1], [dict(ledger, reviewer=role)])
                self.score(*args, "--adjudications", tie, expected=2)

    def test_conflicting_retries_cannot_hide_under_language_or_missing_engine(self):
        pairs = [pair(1)]
        labels = self.labels(pairs)
        self.blind(labels)
        self.both_reviews()
        args = self.release(pairs, labels)
        for other in (dict(pair(1), input_language="auto", rust=dict(engine="trial", text="Other.")),
                      dict(pair(1), rust=dict(engine="unavailable", text=""), status="unavailable"),
                      dict(pair(1), rust=dict(engine="Unknown", text=""), status="failed"),
                      dict(pair(1), rust=dict(engine=" ", text=""), status="failed"),
                      dict(pair(1), rust=None, status="unavailable"),
                      dict(pair(1), rust=None, status="failed")):
            with self.subTest(status=other["status"], rust=other["rust"]):
                (self.root / "archive").write_text(json.dumps(dict(schema=2, articles=[*pairs, other])))
                self.score(*args, expected=2)

    def test_no_pin_in_capture_needs_independent_caller_provenance(self):
        pairs = [pair(1)]
        labels = self.labels(pairs)
        self.blind(labels)
        self.both_reviews()
        capture = dict(pairs[0])
        del capture["reference"]
        args = self.release([capture], labels)
        self.assertIn("caller_pin_required", self.score(*args)["blockers"])
        pinned = self.pinned_score(*args)
        self.assertNotIn("caller_pin_required", pinned["blockers"])
        self.assertEqual(pinned["caller"]["commit"], "a" * 40)
        self.assertEqual(len(pinned["capture_sha256"]), 64)
        self.score(*args, "--caller-commit", "HEAD", "--caller-repo", self.root, expected=2)

    def test_rejects_unsupported_caller_or_engine(self):
        good = f"newspaper3k @ git+https://github.com/Emalphapython/newspaper.git@{REFERENCE}\n"
        cli = 'json!({"engine":"trial"})'
        for files in (("", cli), (good.replace(REFERENCE, "b" * 40), cli), (good*2, cli),
                      (good, cli.replace("trial", "other"))):
            with self.subTest(), patch.object(story_review, "caller_files", return_value=files):
                with self.assertRaises(ValueError):
                    story_review.caller_pin(self.root, "a" * 40, "trial")

    def test_numeric_ids_cannot_disclose_parser_labels(self):
        self.prepare([dict(pair(1), id="python-ref__rust-wins")], expected=2)

    def test_unique_html_or_tracking_query_cannot_inflate_reference_sample(self):
        similar = pair(2)
        similar["html"] = "<header>Updated at noon</header>" + pair(1)["html"]
        similar["html_sha256"] = hashlib.sha256(similar["html"].encode()).hexdigest()
        similar["python"]["text"] = pair(1)["python"]["text"].replace(" ", "   ")
        self.prepare([pair(1), dict(similar, input_url=pair(1)["input_url"] + "?utm_source=test")],
                     expected=2)
        self.prepare([pair(1), similar], expected=2)

    def test_missing_reference_or_unknown_status_fails_closed(self):
        unpinned = pair(1)
        del unpinned["reference"]
        for bad in (unpinned, dict(pair(1), python_status="not_a_status", python={"text": ""}),
                    dict(pair(1), status="x", rust={"text": "", "engine": "trial"})):
            with self.subTest():
                self.prepare([bad], expected=2)

    def test_blank_reference_recoveries_and_failures_are_separate(self):
        pairs = [pair(i) for i in range(4)]
        for i, status in enumerate(("empty", "empty", "failed")):
            pairs[i].update(python_status=status, python=dict(text=""))
        pairs[0]["rust"]["text"] = f"{lead(0)} {detail(0)}"
        pairs[1].update(status="empty", rust=dict(engine="trial", text=""))
        pairs[3].update(status="failed", rust=dict(engine="trial", text=""))
        self.blind(self.labels(pairs))
        self.both_reviews()
        stats = self.score()["languages"]["en"]
        self.assertEqual(stats["eligible"], 0)
        self.assertEqual(stats["python_empty"], 2)
        self.assertEqual(stats["recovered"], 1)
        self.assertEqual(stats["failed_pairs"], 2)
        self.assertEqual(stats["paired_rust"]["retained"], 0)
        self.assertEqual(stats["source_eligible"], 4)
        self.assertEqual(stats["rust"]["critical_losses"], 2)
        self.assertIn("failed_pairs", stats["failures"])

    def test_nonblank_boilerplate_is_not_reference_reporting(self):
        item = pair(1)
        item["python"]["text"] = EXTRA
        item["rust"]["text"] = f"{LEAD} {DETAIL}"
        self.blind(self.labels([item]))
        for person in ("one", "two"):
            vote, = self.review(person)
            for side in "AB":
                if self.packets[0][side]["text"] == EXTRA:
                    vote[side]["identity"] = "wrong_story"
            write(self.root / person, [vote])
        result = self.score()["languages"]["en"]
        self.assertEqual(result["eligible"], 0)
        self.assertEqual(result["python_no_reporting"], 1)
        self.assertEqual(result["paired_rust"]["retained"], 0)
        self.assertEqual(result["rust"]["retained"], 1)

    def test_fragments_and_comment_variants_do_not_count_twice(self):
        modified = pair(2)
        modified["html"] = pair(1)["html"] + "<!-- another cache -->"
        modified["html_sha256"] = hashlib.sha256(modified["html"].encode()).hexdigest()
        fragment = dict(pair(2), input_url=pair(1)["input_url"] + "#section")
        for duplicate in (fragment, modified):
            with self.subTest():
                self.prepare([pair(1), duplicate], expected=2)
        self.prepare([pair(1)])
        prior = self.run_dir / "sources.jsonl"
        self.run_dir = self.root / "new"
        for duplicate in (fragment, modified):
            with self.subTest():
                self.prepare([duplicate], "--seen", prior, expected=2)

    def test_reviewer_handles_and_unambiguous_anchors(self):
        self.blind(self.labels([pair(1)]))
        write(self.root / "one", self.review("one"))
        for name in ("one\u200b", "one\u0301", "sour\ufeffce", "two people"):
            with self.subTest(name=name):
                write(self.root / "two", self.review(name))
                self.score(expected=2)
        for hits in ([LEAD, LEAD], ["r", "e"], [LEAD, "river rose"]):
            row, = self.review("two")
            row["A"]["hits"] = hits
            with self.subTest(hits=hits):
                write(self.root / "two", [row])
                self.score(expected=2)

    def test_source_anchors_handles_and_original_integrity(self):
        labels = self.labels([pair(1)])
        labels[0]["facts"][1]["quote"] = LEAD
        self.cli("blind", self.run_dir, write(self.facts, labels), expected=2)
        labels[0]["facts"][1]["quote"] = DETAIL
        labels[0]["analyst"] = "reader\u200b"
        self.cli("blind", self.run_dir, write(self.facts, labels), expected=2)
        labels[0]["analyst"] = "reader"
        original = self.run_dir / "originals" / (labels[0]["html_sha256"] + ".txt.gz")
        original.write_bytes(gzip.compress(b"wrong page"))
        self.cli("blind", self.run_dir, write(self.facts, labels), expected=2)

    def test_zero_width_ids_and_reference_bodies(self):
        for bad in (dict(pair(1), id="1\u200b"), dict(pair(1), python={"text":"\u200b"})):
            with self.subTest():
                self.prepare([bad], expected=2)

    def test_swapped_anchors_need_adjudication(self):
        self.blind(self.labels([pair(1)]))
        write(self.root / "one", self.review("one"))
        row, = self.review("two")
        for side in "AB":
            if DETAIL in self.packets[0][side]["text"]:
                row[side]["hits"].reverse()
        write(self.root / "two", [row])
        self.assertEqual(self.score()["unresolved"], ["1"])
        third = write(self.root / "three", self.review("three"))
        self.assertEqual(self.score("--adjudications", third)["unresolved"], [])

    def test_languages_remain_required_even_if_only_detected_or_previously_seen(self):
        first = pair(1)
        first["rust"]["language"] = "sv"
        first["python"]["language"] = "fi"
        prior = self.root / "prior"
        prior.write_text('{"languages":{"ro":{}}}')
        self.prepare([first], "--prior-gate", prior)
        source, = read(self.run_dir / "sources.jsonl")
        self.blind([dict(id="1", html_sha256=source["html_sha256"], language="en", analyst="source",
                         story="Flood", facts=[dict(fact="Depth", quote=LEAD, severity="critical"),
                                               dict(fact="Closures", quote=DETAIL, severity="material")])])
        self.both_reviews()
        self.assertTrue({"sv", "fi", "ro"} <= self.score()["languages"].keys())

    def test_source_view_original_and_exclusions(self):
        for html, expected in [
            ('<article>The court said <span aria-hidden="true">not </span>guilty.</article>',
             "The court said not guilty."),
            ("<head><title>News</title><article>Schools closed.</article>", "Schools closed."),
            ("<p hidden>ad<p>Schools closed.</p>", "Schools closed."),
        ]:
            with self.subTest(html=html):
                self.assertEqual(Visible.extract(html), expected)
        item = pair(1)
        labels = self.labels([item])
        original = self.run_dir / "originals" / (item["html_sha256"] + ".txt.gz")
        self.assertEqual(gzip.decompress(original.read_bytes()).decode(), item["html"])
        del labels[0]["story"], labels[0]["facts"]
        labels[0].update(exclusion_reason="dead_page", note="Missing.")
        self.cli("blind", self.run_dir, write(self.facts, labels), expected=2)

    def test_match_paired_reviews_and_exact_attempt(self):
        pairs = [pair(1), pair(2)]
        labels = self.labels(pairs)
        labels[1]["language"] = "ja"
        self.blind(labels)
        self.both_reviews()
        args = self.release(pairs, labels)
        self.assertFalse(self.score(*args)["paired_gate"]["pass"])
        for changed in (dict(pair(1), status="empty"), dict(pair(1), reference="wrong"),
                        dict(pair(1), input_language="ja"),
                        dict(pair(1), rust=dict(pair(1)["rust"], title="Other")),
                        dict(pair(1), rust=dict(pair(1)["rust"], text="Other story."))):
            with self.subTest():
                (self.root / "archive").write_text(json.dumps(dict(schema=2, articles=[changed, pairs[1]])))
                self.score(*args, expected=2)
        args = self.release(pairs, labels)
        ledger = read(args[-1])
        ledger[0]["language"], ledger[1]["language"] = "ja", "en"
        write(args[-1], ledger)
        self.score(*args, expected=2)

    def test_paired_parity_can_retain_a_shared_omission(self):
        first = pair(1)
        first["python"]["text"] = first["rust"]["text"] = LEAD
        items = [first, pair(2)]
        labels = self.labels(items)
        self.blind(labels)
        self.both_reviews()
        args = self.release(items, labels)
        ledger = read(args[-1])
        ledger[0]["outcome"] = "retained"
        write(args[-1], ledger)
        report = self.score(*args)
        self.assertEqual(report["paired_gate"]["languages"]["en"]["retained"], 1)
        self.assertEqual(report["languages"]["en"]["rust"]["retained"], 0)
        ledger[1]["outcome"] = "retained"
        write(args[-1], ledger)
        self.score(*args, expected=2)

    def test_identity_precision_and_critical_limits(self):
        counts = Counter(target=199, empty=1, supported=360, missed=40, intrusions=40, retained=190)
        self.assertEqual(failures(metrics(counts), 200, 0), [])
        for change, reason in ((dict(target=198, empty=2), "identity_below_threshold"),
                               (dict(empty=0, wrong_story=1), "wrong_story"),
                               (dict(critical_losses=1), "critical_loss"),
                               (dict(intrusions=41), "precision_below_threshold"),
                               (dict(retained=189), "retention_below_threshold")):
            with self.subTest(reason=reason):
                self.assertIn(reason, failures(metrics(Counter({**counts, **change})), 200, 0))
        self.assertAlmostEqual(metrics(Counter(supported=1, missed=1))["f2"], 5/9)

    def test_harmless_noise_and_wrong_story(self):
        pairs = [pair(1), pair(2), pair(3)]
        clutter = "Photo credit, reproduction notice and publication details. " * 3
        pairs[0]["rust"]["text"] = f"{LEAD} {DETAIL} {clutter}"
        self.assertGreater(len(clutter) / len(pairs[0]["rust"]["text"]), 0.25)
        pairs[1]["rust"]["text"] = EXTRA
        pairs[2].update(status="empty", rust=dict(engine="trial", text=""))
        self.blind(self.labels(pairs))
        for name in ("one", "two"):
            rows = self.review(name)
            for side in "AB":
                if "Photo credit" in self.packets[0][side]["text"]:
                    rows[0][side].update(noise="harmless")
                if self.packets[1][side]["text"] == EXTRA:
                    rows[1][side].update(identity="wrong_story")
            write(self.root / name, rows)
        english = self.score()["languages"]["en"]
        self.assertEqual(english["rust"]["harmless"], 1)
        self.assertEqual(english["rust"]["retained"], 1)
        self.assertEqual(english["rust"]["critical_losses"], 2)
        self.assertEqual(english["rust"]["empty"], 1)
        self.assertIn("wrong_story", english["failures"])

    def test_seen_cases_are_rejected_even_with_new_ids(self):
        self.prepare([pair(1)])
        old = self.run_dir / "sources.jsonl"
        self.run_dir = self.root / "holdout"
        self.prepare([dict(pair(1), id="99")], "--seen", old, expected=2)

    def test_rejects_duplicate_stale_and_mismatched_sources(self):
        for bad in (dict(pair(2), id="1"), dict(pair(2), input_url=pair(1)["input_url"]),
                    dict(pair(1), id="2", input_url="https://example.org/2"),
                    dict(pair(2), html="changed"), dict(pair(2), reference="another"),
                    dict(pair(2), rust=dict(engine="other", text="x"))):
            with self.subTest(keys=bad.keys()):
                self.prepare([pair(1), bad], expected=2)
        labels = self.labels([pair(1)])
        labels[0]["facts"][0]["quote"] = SECRET
        self.cli("blind", self.run_dir, write(self.facts, labels), expected=2)
        write(self.pairs, [dict(pair(1), python=dict(text="changed"))])
        self.assertIn("changed", self.cli("blind", self.run_dir, self.facts, expected=2))

    def test_run_scope_and_analyst_labels_are_frozen(self):
        labels = self.labels([pair(1)])
        self.blind(labels)
        self.both_reviews()
        labels[0]["facts"][0]["severity"] = "material"
        write(self.run_dir / "facts.jsonl", labels)
        self.assertIn("blind packets changed", self.score(expected=2))
        manifest = self.run_dir / "manifest.json"
        config, = read(manifest)
        config["scope"] = "development"
        write(manifest, [config])
        self.assertIn("run manifest changed", self.score(expected=2))

    def test_missing_or_forged_evidence_cannot_pass(self):
        self.blind(self.labels([pair(1)]))
        write(self.root / "one", self.review("one"))
        write(self.root / "two", [])
        self.assertEqual(self.score()["unresolved"], ["1"])
        for reviewer in ("one", "source"):
            write(self.root / "two", self.review(reviewer))
            self.score(expected=2)
        for bad in ("token", "quote", "hits", "noise"):
            row, = self.review("two")
            if bad == "token":
                row["token"] = "outdated"
            elif bad == "quote":
                row["A"]["hits"][0] = SECRET
            elif bad == "hits":
                row["A"]["hits"] = []
            else:
                row["A"].update(noise="harmless", intrusions=[LEAD])
            write(self.root / "two", [row])
            self.score(expected=2)


if __name__ == "__main__":
    unittest.main()
