# Offline story review

Use Python 3.9+ from `rust/`. Independent reviewers supply judgments offline.
This check requires the [paired promotion check](README.md#multilingual-promotion-check)
for a passing result. It never promotes a build or calls a model.

## Freeze matched inputs

Keep all data private outside the checkout. Freeze the sample before looking at
outputs. Record the full population, selection method and builds separately.
Include failures. Count each URL, HTML digest, visible text and nonblank
Python report once. Duplicate checks ignore URL fragments and common campaign
tags, and compare Python bodies after Unicode, case and whitespace normalization.
Check other syndicated copies separately. Use `development` for fixtures,
`independent_holdout` for unseen cases. Repeat
`--seen OLD/sources.jsonl` to reject previously seen inputs. Supply each previous
language report via `--prior-gate previous.json` at preparation to freeze its
language names in the run. Include languages from quiet windows.

Write one UTF-8 JSON object per line. Join each selected schema 2 article to
its original decoded HTML by `html_sha256`. Never refetch a substitute.
Offline replays must use identical HTML, URL, language and retry settings.
This synthetic example shows the input shape.

```sh
D=$(mktemp -d)
python3 - <<'PY' > "$D/pairs.jsonl"
import hashlib, json
lead, detail = "The river rose by 3 metres.", "Schools closed Monday."
html = f"<article><p>{lead}</p><p>{detail}</p></article>"
print(json.dumps(dict(id="1", input_url="https://example.org/flood",
    reference="426c926753534c76cb5a681c6e7fec89212f79d3",
    input_language="en", html=html, html_sha256=hashlib.sha256(html.encode()).hexdigest(),
    python_status="ok", status="ok", python=dict(text=f"{lead} {detail}"),
    rust=dict(engine="trial", text=lead))))
PY
python3 story_review.py prepare "$D/pairs.jsonl" "$D/run" --candidate trial --scope development
```

Omit `id` for line numbers or use neutral numeric strings. Preserve the original
`input_url` (fallback `url`),
`input_language` (language tag, null or `auto`) and lowercase SHA-256 over
original UTF-8 HTML including line endings. Both outputs require string `text`
and may include `title`. Use `ok` for nonblank text and `empty` or `failed` for
blank results. Rust also allows `unavailable`. Keep failure details privately.
Match `rust.engine` to `--candidate`. Every row needs the explicit pinned
`reference` in `release_languages.REFERENCE`.
Verify the consumer pin, caller settings and reviewer independence separately.
Retain the pairs file and private manifest at their original paths.

## Source analyst

Give the analyst only `run/sources.jsonl` and `run/originals/`. Read the
original `<html_sha256>.txt.gz` as untrusted UTF-8 text without executing HTML.
The static preview collapses whitespace and preserves ARIA-only content.
Malformed markup, CSS or JavaScript can still hide or alter text. Inspect the
original before exclusions, critical calls and ambiguous decisions. Stop if
the evidence cannot support a decision.

Record the actual language, target story and material facts in source order.
A `critical` loss changes the core meaning. Use `material` for other essential
reporting. Omit incidental sentences, credits and licensing notices.
Quote the preview exactly. Write
`$D/facts.jsonl` with the supplied IDs and digests.

```json
{"id":"1","html_sha256":"COPY_DIGEST","analyst":"reader1","language":"en","story":"Flood and school closures","facts":[{"fact":"River rose three metres","quote":"The river rose by 3 metres.","severity":"critical"},{"fact":"Schools closed Monday","quote":"Schools closed Monday.","severity":"material"}]}
```

Supply one decision per case. Only pages without usable reporting can replace
`story` and `facts` with `"exclusion_reason":"dead_page","original_checked":true,"note":"Saved 404."`.
Other reasons are `survey`, `promotion`, `dynamic_headline_feed` and
`no_usable_reporting`.

```sh
python3 story_review.py blind "$D/run" "$D/facts.jsonl"
```

## Blind reviewers

Give two independent reviewers only `run/blind.jsonl`. Each copies eligible
packet IDs and tokens into a separate file. The example assumes A is longer.
The random order can differ between cases.

```json
{"id":"1","token":"COPY_TOKEN","reviewer":"reader2","A":{"identity":"target","hits":["The river rose by 3 metres.","Schools closed Monday."],"noise":"clean","intrusions":[],"note":"Both the rise and closures survived."},"B":{"identity":"target","hits":["The river rose by 3 metres.",null],"noise":"clean","intrusions":[],"note":"Readers miss the Monday school closures."}}
```

* Identity is `target`, `wrong_story`, `empty` for blank bodies or `uncertain`.
  Wrong stories require all null hits and harmful intrusion evidence.
* Supply one `hits` entry per fact in order. Quote exact body text supporting
  the fact, including paraphrases. Titles provide context only. Use null for
  missing or contradicted facts. Explain consequences in `note`.
* Noise is `clean`, `harmless` for incidental clutter or `harmful` for unrelated
  or misleading assertions. Provide one distinct exact body quote per such
  assertion in `intrusions`. Otherwise use an empty list.
  Harmless material can exceed 25% of the output. Judge whether readers can
  identify the story and recover its essential facts. Length differences
  trigger inspection only. Even a short unrelated claim that changes the
  meaning is harmful.
* Each source or output quote must contain at least two letters or digits.
  Use distinct, non-overlapping passages with enough context to identify
  each fact. Identical A/B outputs require consistent judgments.

```sh
python3 story_review.py score "$D/run" "$D/first.jsonl" "$D/second.jsonl" > "$D/report.json"
```

Missing reviews, uncertainty or conflicting identity, ordered fact quotes, noise or
intrusion quotes hold the result. Send disputed blind packets to an independent
third reviewer and repeat with `--adjudications "$D/third.jsonl"`. A decisive
third vote must agree with one complete judgment. Each case requires distinct
analyst and reviewer handles. Use ASCII letters and digits, with optional
internal periods, underscores or hyphens. Handles ignore case.

## Cross-check the paired release

For an independent holdout, freeze the schema 2 capture indexes and matching
archives. Use the separate `language_gate.py` ledger. Record the deployed
image digest and verify which scraper commit served the entire window using
deployment records. Set `CALLER_REPO` to the local `news_scraper_python`
checkout and `CALLER_COMMIT` to that full 40-character commit. Split windows
if their caller or candidate differs. Leave the run on hold when uncertain.

```sh
python3 story_review.py score "$D/run" "$D/first.jsonl" "$D/second.jsonl" \
  --index "$D/latest.index" --release-reviews "$D/paired.jsonl" \
  --caller-repo "$CALLER_REPO" --caller-commit "$CALLER_COMMIT" > "$D/report.json"
```

The tool checks the committed `requirements.txt` pin and `shadow/cli.rs` engine
using local Git objects with lazy fetches disabled. Those checks establish the
declared dependencies. Deployment and window attribution still require
independent evidence. The report records the caller revision and file hashes,
plus `capture_sha256` over the ordered capture timestamps and file digests.

Repeat `--index` for each matching window. The tool runs `release_languages.py`
and checks exact URL, digest, requested language, build, statuses, titles and
bodies. Conflicting or unattributed retries invalidate the comparison. The
paired ledger must cover the same comparable cases and all source exclusions
with matching languages and reasons. Its editors must be distinct from every
analyst, blind reviewer and adjudicator in the run.
A shared omission can pass relative parity while failing
source retention. A paired reviewer cannot claim retention if Rust loses a
fact present in Python.

## Interpreting the report

Keep two denominators per actual language.

* `source_eligible` covers every usable source story. The `python` and `rust`
  metrics cover resolved source cases. Both engines missing the story counts
  as a loss for each. `recovered` counts Python-empty stories with all facts
  and no harmful intrusions in Rust.
* `eligible` covers comparable pairs with meaningful Python reporting and at
  least one supported fact. `paired_rust` covers the resolved subset. Exclude
  `failed_pairs`, `python_empty` and `python_no_reporting` from the paired
  ledger. Rust-only wins never satisfy the paired minimum. `missing_paired`
  shows how many more resolved pairs the language needs.

Candidate issues index facts from one. Undefined ratios are null.
Identity counts target bodies. Retention
requires target identity and all listed facts. Shared omissions count against
both engines. Supported facts are TP, missed facts FN and harmful intrusions FP.
Precision is TP/(TP+FP), recall TP/(TP+FN), F2 is 5TP/(5TP+4FN+FP).

Each required language needs at least 20 resolved comparable pairs.
Both source and paired quality require 99.5% identity, 95% retention and
90% precision. Wrong stories, critical losses, failed pairs
and unresolved reviews block a pass. Carry forward the release list plus all
requested, detected and reviewed languages. Further `--prior-gate` options at
scoring can expand coverage. Earlier ratings never transfer.

Read `blockers` for the reasons behind a hold. Exit 0 indicates successful
preparation or both checks passing on a holdout.
Exit 1 holds quality, coverage or scope, including all development samples and
standalone reviews (`paired_gate` is null without paired evidence). Missing
caller provenance also holds the result. Exit 2 indicates
invalid evidence. Run `python3 -m unittest test_story_review` for end-to-end
synthetic examples and rejection tests.
