# EM Alpha Newspaper

The `emalpha-newspaper` crate extracts an article from decoded HTML. It works
offline without a Python runtime. The optional Python wheel has the same
distribution name and imports as `emalpha_newspaper`.

## Multilingual promotion check

Run from this directory. Keep indexes, archives and review files private.
The index is a JSON list of pairs containing an ISO timestamp and a relative
path to a schema 2 archive from the same directory. Include all windows
being assessed. The first command prioritizes investigations. Its flags
are not labels for the independent review.

```sh
python3 shadow_languages.py latest.index --review
python3 release_languages.py reviews.jsonl --candidate r29b --index latest.index
```

Save each report privately. On later runs add `--prior-gate previous.json`
to carry over every required language, including ones absent from the
current traffic. This option can be repeated. Prior ratings, counts and
capture evidence never contribute to the new candidate.

Use a fresh, independently selected sample of matched production attempts.
Freeze the sample before reading outputs, blind the parser names, include
failures and record all outcomes using the schema in `language_gate.py`.
Review the actual language even for automatic detection. Confirm the Python
revision against the consumer pin. The archive provides an engine label and
input digest, so record the deployed build digest separately for traceability.
Do not reuse an engine label across builds.

The check covers the 26 languages requested on December 21–22, 2026,
Afrikaans, Azerbaijani and Hindi observed in subsequent reviews, and
languages in supplied indexes and reviews. The Afrikaans discovery page was promotional
and contributes no eligible reporting evidence. Extend `REQUIRED` when new
languages appear. Promotion requires 95% retention in each language and at
least 20 eligible stories per language. This starting minimum is a screening
threshold, not a statistical guarantee. Report missing evidence explicitly.
Exit 0 passes, 1 holds promotion and 2 indicates invalid evidence. A shadow
build can collect evidence while promotion is on hold. Keep title, date,
latency and resource checks separate from the editorial result.

A pass here measures retention relative to Python. A shared omission can
still leave readers without the central fact. Before a primary switch,
also run the [independent source review](STORY_REVIEW.md) on a frozen sample
of original HTML from the same shadow build. Never substitute later copies.
The source analyst records essential facts before two reviewers see the
anonymized outputs. The combined report checks the caller pin, exact paired
attempts, harmful additions, missed facts and wrong stories. A legitimate
shorter account can pass. A wrong story, critical omission or unresolved
review keeps the decision on hold. Keep shared misses and Rust-only wins in
the source totals, separate from the paired minimum.

The 99.5% identity target is a measured rate in the reviewed sample. Give
the underlying counts and sample limitations. In particular, twenty perfect
reviews in a language cannot establish 99.5% accuracy on future traffic.
A pass on the editorial checks still requires separate operational and
performance evidence before any switch.

## Native use

Add the crate by path from the consuming Rust project with
`cargo add emalpha-newspaper --path /path/to/newspaper/rust`.

```rust
use emalpha_newspaper::parse_with_url;

let article = parse_with_url(
    "<title>Markets rise</title><article><p>The market rose again today.</p></article>",
    "https://example.org/2024/03/01/markets",
    "en",
);
assert_eq!(article.title, "Markets rise");
assert_eq!(article.text, "The market rose again today.");
assert_eq!(article.publish_date.as_deref(), Some("2024-03-01T00:00:00"));
```

Pass correctly decoded HTML whenever possible. Some callers read a legacy
multibyte response as UTF-8 with Python's `backslashreplace` error handler.
When both the title and a block of prose consist mostly of byte escapes,
the parser checks for a consistent encoding declaration in the document
head. It parses the repaired HTML only when re-encoding the result reproduces
the original bytes and decoding preserves every ASCII byte. Mixed
encodings, missing declarations and ambiguous single-byte data can leave
the original text unchanged. This conservative check can also decline
Big5 or Shift_JIS text whose multibyte characters consume ASCII bytes.
Run `cargo test --locked --test legacy_text` for examples.

Use `parse(html, language)` when no URL is available. An empty language uses
the root HTML language. Unknown languages use English stopwords. The article
keeps raw date candidates and the resolved ISO 8601 value. The first URL date candidate is checked before metadata. An incomplete or
invalid candidate falls through to metadata. Dates followed by numeric IDs
in the slug are a fallback when metadata is absent. A compact date directory
can also supply the day when the numeric filename repeats that date. The ID
does not supply a time of day. Numeric offsets are
preserved. Ambiguous abbreviations such as IST produce a local time without an offset.

For a nonempty story with a URL and a matching heading, a single visible
article clock can fill a missing publication time when separate publication
metadata confirms the same instant. An existing UTC result can change its
displayed calendar day only when both the article clock and its own
structured publication record agree on a local timestamp for that instant.
This matters to callers that compare local dates. The parser never applies
the machine's time zone. The raw candidate list stays in its original order.
Run `cargo test --locked --test publisher_clock` for rollover and conflict cases.

## Recovering an empty or clipped article offline

`parse_with_url` can recover a missing body from a Next.js primary record,
a Nuxt indexed news response, or an Arc Fusion story literal on a failed
article layout. These readers require corroborating page and story metadata.
They read data without executing scripts. Unknown routes, mismatched articles
and detected access restrictions do not qualify.

For a clipped Arc Fusion article, the parser can continue the introduction
from the publisher's public, published story. The URL, article ID, headline,
access declarations and visible text must agree. A conflicting amount or
negation keeps the original selection. A video caption alone cannot identify
the story. This path also works on saved HTML without a network connection.

When a body is still empty, `inspect(html, url, language)` returns the article
and at most one unambiguous same-origin HTTPS JSON alternate declared in
the head. To audit declarations even on successful pages, use
`article_links::discover(html, url)`. Neither call makes a request.
A declaration is only a candidate. There is no endpoint guessing, script
evaluation, automatic HTTP client or browser dependency.

For an authorized response cache keyed by the full declared URL, use

```rust
use emalpha_newspaper::parse_with_cache;
use std::collections::HashMap;

let cache: HashMap<String, String> = HashMap::new();
let html = r#"<link rel="alternate" type="application/json" href="/wp-json/wp/v2/posts/24">"#;
let article = parse_with_cache(html, "https://publisher.example/news/exports/", "en",
    |key| cache.get(key).map(String::as_str));
assert!(article.text.is_empty()); // No matching cached response.
```

The cache callback runs at most once. A miss, wrong post ID, unsupported
schema, restricted record or invalid response preserves the HTML result.
`parse_response(json, page_url, language)` is a separate entry point for
a public WordPress post or an active Parliament post supplied by a caller
that has already verified the response source and access. A matching slug
alone does not establish provenance. Keep untrusted references out of
network clients unless access, DNS, destination and redirect policies have
been checked independently.

The Python extension exposes `inspect_article(html, url, language)` returning
`((title, text, publish_date, meta_lang), links)`, and
`parse_cached_article(html, url, language, response_url, json)` returning
those four fields. `parse_article_response(json, url, language)` returns the
fields or `None`. These functions leave the scraper's retry and download
policy under caller control. A recovered body can still lack a date.

## Optional Python integration

From the repository root with Rust and Python 3.11+ available, install
`python -m pip install ./rust` for the standalone wheel. For the compatibility
adapter, also install the local fork and its Python dependencies. The wheel
alone does not replace an existing installation of the fork.

```python
from newspaper import Article

article = Article("https://example.org/story", language="en",
                  fetch_images=False, parser_engine="rust")
article.set_html("<article><p>The market rose again today.</p></article>")
article.parse()
print(article.title, article.text, article.publish_date)
```

The checkout defaults to Python. Set `NEWSPAPER_ENGINE=rust` with the
standalone extension installed to opt in. The adapter uses Rust for the
headline, body, language detection and publication date. Python supplies
legacy fields such as authors and DOM handles on demand. Image fetching
can make network requests. Disable it for offline comparisons. Retaining
article HTML or requesting legacy fields adds processing and memory cost.
The standalone Rust crate does not download pages, discover sources,
summarize or extract keywords. Language-specific segmentation, article
boundaries and full dateutil grammar remain incomplete.

An explicit `parser_engine="python"` or `parser_engine="rust"` is local
to that article even if another caller shares its configuration. These
lowercase values also apply to `NEWSPAPER_ENGINE`. An invalid effective
setting raises `ValueError` during construction, before a caller can
misinterpret it as a failed download. Old serialized configurations
without an engine setting retain Python behavior. An empty Rust body
stays empty so the caller can retry. There is no automatic Python parse
on a Rust miss.

Run the offline API checks from the repository root with the standalone
extension installed.

```sh
python -m unittest rust.test_article_api rust.test_compatibility rust.test_offline_state
```

### Combined newspaper3k wheel

From the repository root with Maturin and the fork dependencies installed,
use a fresh output directory and an isolated Python environment.

```sh
python rust/build_dropin.py --out rust/target/dropin
python -m pip install --no-deps --target rust/target/installed rust/target/dropin/*.whl
python -I rust/check_dropin.py rust/target/installed
```

This wheel bundles the extension as `newspaper.emalpha_newspaper`. It
uses Rust by default with the existing `from newspaper import Article`
API. Use the wheel in place of the pinned newspaper3k dependency in a
test environment. Build for the target platform and test before rollout.
Set `NEWSPAPER_ENGINE=python` and restart to switch back to Python.
Reinstall the pinned fork for a complete rollback.

The combined wheel is for in-process testing. A shadow that invokes Rust
separately still needs the Python parser as its reference. Installing the
combined wheel with its defaults in that shadow would compare Rust with itself.

### Reading saved article sections

The regular parser accepts public previews, including expandable text and
comparison rows when their column order matches the title. A nonempty preview
can prevent a caller from retrying. It does not establish full article coverage.

For local HTML you are authorized to process, Rust exposes
`archived_body(html, &article.title)`. The same function is available directly
on the extension in Python.

```python
from emalpha_newspaper import archived_body

stored_section = archived_body(saved_html, article.title)
```

This separate reader can return subscriber-marked text already stored in the
input. It never downloads a page or runs JavaScript. It requires a single
matching structured headline and returns either the stored article body or
a declared section. If a restricted section is absent, a unique reader copy
with the entire visible introduction and matching title may also qualify. A section may omit or repeat the introduction. Keep the
result separate from the regular body until you check for overlap. Missing or
ambiguous matches return `None`. The scraper adapter never calls it automatically.

### Release checks for consumers

The scraper pin `426c926753534c76cb5a681c6e7fec89212f79d3` predates the
adapter and silently ignores the engine option. Update the fork dependency
and its lock file together when testing a migration. Install the matching
wheel built for the target OS and architecture. Use a fresh environment.
An older wheel may expose `parse` without `parse_article_with_metadata`.

Verify engine selection before accepting traffic. Run this from outside
the checkout to test the fork with the standalone extension. Use the
combined wheel check above for the bundled installation.

```sh
NEWSPAPER_ENGINE=rust python - <<'PY'
from newspaper import Article
from emalpha_newspaper import parse_article_with_metadata

def check(html):
    a = Article("https://example.org/story", fetch_images=False, language="en")
    if getattr(a.config, "parser_engine", None) != "rust":
        raise RuntimeError("The installed fork ignored NEWSPAPER_ENGINE")
    a.set_html(html)
    a.parse()
    return a

if check("<article><p>Access denied</p></article>").text:
    raise RuntimeError("The caller would skip a retry")
body = "The city council will meet on Friday to consider the new plan."
a = check('<meta property="article:published_time" content="2021-07-01T1230Z">'
          f'<article><p>{body}</p></article>')
if a.text != body or not a.publish_date or a.publish_date.isoformat() != "2021-07-01T12:30:00+00:00":
    raise RuntimeError("Body or date mismatch")
PY
```

Compare saved requests with the same explicit language, fallback order and
date windows as the caller. Review severe truncation and repeated short
responses even when both bodies are nonempty. Validate on a separate set
of manually reviewed pages before enabling writes. Keep Python as the
default until these checks pass. For the standalone setup, unset the variable and
restart to restore Python. No new downloads are needed for a paired comparison.

## Empty bodies and article boundaries

The caller may retry a URL when the body is empty. The parser first scores
visible prose. Empty results can trigger local recovery from published
structured data, completed server-rendered segments, or a page layout that
encloses a corroborated story. These passes reuse the supplied document.
They do not fetch a URL or run JavaScript.

`src/stream.rs` recognizes literal React completion and insertion messages.
It follows reachable templates for at most six passes and reorders inserted
segments by their slots. Incomplete streams, conflicting access signals and
hidden text can still yield empty or partial results. A video page may
yield its written description. A gallery or live blog may lack a single
article body. Treat these distinctions as part of the migration review.

Use `cargo test --locked --test streamed --test free_stream --test explicit_free`
for stream and access controls. Use `cargo test --locked --test anchors
--test story_wrappers --test recovered_quality --test prose_modules` for
misnested links, layout filters and multi-section stories.

R29R preserves reporting even when it shares a page with ads or financial
disclosures. A recognized signup prompt or disclosure alone must leave the
body empty so callers can retry. The parser does not rank the business
relevance of a story. Run these offline checks for the selection boundaries.

```sh
cargo test --locked --test prompt_competition --test standalone_widgets \
  --test disclaimer --test fusion_story --test list_articles \
  --test login_panel --test staged_story
```

R29S keeps a selected story when a sidebar repeats its opening. If the
body is empty, a visible article column can still supply the report when
its headline and lead match the publisher's metadata. A one-line dispatch
needs matching visible text and its own timestamp. The timestamp alone
does not set the publication date. A signup prompt or financial notice
recognized as the entire result leaves the caller free to retry.

Test these cases alongside public previews, completed stream segments,
Korean paragraphs with emphasis and public Japanese application data.

```sh
cargo test --locked --test inline_ad_layout --test dispatch \
  --test page_shells --test staged_public --test stream_summary \
  --test application_state --test standalone_widgets
```

R29T groups paragraphs and headings that belong to one feature, even
when each is in its own panel. A linked card collection stays separate.
When the main pane shows only a loading indicator and its translated
label, keep the body empty so the caller can retry. Check both cases with
`cargo test --locked --test staged_story --test standalone_widgets`.

R29U treats a complete signup request or disclosure as an empty result
when every paragraph is a notice. Quoting an invitation or placing one
next to a short report keeps the facts available for downstream scoring.
The supported phrases are deliberately limited. Unknown text can still
reach the caller. A menu label on an outer layout can enclose the real
article, and bold figures split into separate blocks can belong to a
single sentence. On subscription pages preserve a corroborated visible
lead and leave a retry available for a signup screen alone.

```sh
cargo test --locked --test standalone_widgets --test public_lead \
  --test promotional_tails --test editorial_columns --test fragmented_paragraphs
```

R29V recovers a public post when a publisher reuses its comment layout
for the original story. The local headline and page address must agree
with the publisher, and the visible paragraphs must match the full
description. A description alone never supplies the body. An explicit
reply, a conflicting post ID or a restricted panel cannot confirm a story.
The first candidate gets one check so nested replies stay inexpensive.

A missing-post message, a no-comments message or an entire price grid
with repeated masked names can otherwise stop a caller from retrying.
These return empty on their own. Preserve reporting alongside the widget,
named securities and financial ratings. When a page identifies its own
subject and the only selection is a list of other instruments, put the
matching visible profile first. Keep all selected prices because those
figures can be the reason to read an index report. The price grid regression uses
reconstructed paragraphs from paired text. The original HTML is unavailable.

```sh
cargo test --locked --test corroborated_post --test dashboard --test market --test quote_profiles
```

R29W checks whether several timestamps form a live report. If they belong
to separate stories, a matching headline can still identify the requested
article ahead of a longer neighbor. Accept a publisher suffix only when
the page declares that site name. An internal publishing ID on the article
does not disqualify an exact headline. Allow a trailing slash on the permalink
without changing a query value. A conflicting timestamp can reduce date
confidence without making an unrelated story a better match.

A region-specific ad setting on an outer section can surround a complete
report. Keep the main column when the same layout owns the headline and
article. Continue filtering individual ad slots and hidden panels.

```sh
cargo test --locked --test story_identity --test competing_panels --test inline_ad_layout
```

R29X keeps a report when a shared layout places the article column next
to sharing controls. The headline must belong to the surrounding article.
Keep filtering the controls and unrelated panels independently.

For a continuation declared free for this article, compare each editor
block against the publisher's article body. A line break between an
interview question and answer can stand for a space. Keep inline words
intact and exclude unverified text outside the editor blocks. Conflicting
access signals still prevent recovery.

```sh
cargo test --locked --test wrapped_reporting --test front_context
```

R29Y distinguishes an archive page's own report from older updates.
Use the visible paragraph following its headline only when the requested
page, description, dated update identifiers and public live blog agree.
This can recover a summary, not the full story from another page. Do not
apply this to links targeting individual posts.

A standalone editing prompt, a rate limit response with diagnostic IDs,
or text dominated by decoding errors and binary controls leaves the caller
free to retry. Isolated replacement characters are allowed.

```sh
cargo test --locked --test archive_retry --test standalone_widgets --test competing_panels
```

R29Z separates evidence about a report from labels on nearby page elements.
A `no-premium` label on ad inventory need not exclude a completed server
insertion. Require the recovered text to match one public column in full.
Access controls on the story itself still apply.

When a parent contains a short introduction and photo caption, the nested
column can supply the story if its visible paragraphs match the publisher's
article body in full. An active article tab can also outweigh a longer
methodology or directory. Check the headline, two distinct paragraphs,
competing bodies and any publisher metadata before changing the selection.
Treat conflicting article metadata differently from missing metadata.
These checks select visible reporting without rating its investment relevance.

```sh
cargo test --locked --test stream_assets --test stream_summary --test story_identity --test report_outline
```

R30 addresses pages that append a longer story below the requested one.
When the leading candidate is an unmarked block in another section,
look for a link from the requested article to that section's exact heading.
The destination must identify another page. Verify the opening against
the publisher's headline and two distinct visible paragraphs. Keep the
normal selection if the second section appears to be a continuation, if
the publisher's records disagree or if the verified text is split across
groups. Only the verified group can replace the original winner. The
publisher's script supplies evidence without supplying output text.

The regression covers a short report beside a longer sports story,
including Spanish, Korean and Japanese. Its controls keep a subsequent
court ruling when it belongs to the same article. Reordering the sections
or adding a third unrelated block must preserve the requested report.

```sh
cargo test --locked --test story_identity
```

## Offline verification

From the repository root with the extension and Python dependencies installed:

```sh
python rust/test_compatibility.py -v
python rust/test_compatibility.py --report
python rust/benchmark.py python --output rust/target/reference.json
python rust/benchmark.py rust --output rust/target/native.json --compare rust/target/reference.json
```

The benchmark uses a fixed URL and explicit English by default. To test HTML
language detection pass `--language auto` to both commands. It times article
construction, decoding and parsing, excluding file reads. RSS includes the
interpreter and retained benchmark outputs. The Python side performs additional
metadata work. Compare the exact results and changed retry outcomes.

From this directory run `cargo test --workspace --locked` and
`cargo package --locked --allow-dirty` to check the source archive. The
46 stopword lists are bundled for standalone builds. Run
`diff -qr ../newspaper/resources/text stopwords` after dictionary changes.
The saved HTML comparison scripts require the full repository checkout.

For a regression audit, keep the previous Rust JSON before rebuilding. Run
`python rust/body_audit.py reference.json previous.json native.json` using
outputs from the same fixtures and language mode. Exact bodies include
paragraph order and spacing. The separate paragraph count matches repeated
paragraphs up to their frequency in each article, ignoring order. Inspect
extra output and changes to empty bodies before drawing conclusions about
quality or retries. URL lists alone can exercise URL date recognition only.

### Parallel and corpus benchmarks

Run `python rust/benchmark_threads.py --workers 4 --runs 5` from the checkout
with the extension installed. This checks every parallel result against serial
Rust, using decoded fixtures. It includes Python to Rust conversion and thread
scheduling. The process RSS includes cached inputs and serial outputs.

For a larger offline run, supply one URL per line and a private directory
containing decoded UTF-8 HTML. Line zero corresponds to `0.gz` (gzip) or
`0.html` (plain text). Make the URL list and inputs immutable while benchmarking.
From `rust/` run the following commands with fresh output paths.

```sh
cargo build --example corpus --release --locked
target/release/examples/corpus urls.txt pages 1 serial.tsv
target/release/examples/corpus urls.txt pages 6 parallel.tsv
```

The optional final two arguments limit the run to a zero-based range with an
exclusive upper bound. Sort rows by index and compare all columns except
`parse_ns` between runs of the same build. Wall time includes reads,
decompression, hashing and writing output. Summed parse time overlaps across
workers. Missing pages, invalid UTF-8 and read failures are counted separately.
An `ok` row only establishes a nonempty body. Identical bodies across URLs can
be syndication, boilerplate or blocks. Check samples before drawing conclusions.

For paired Python API checks, supply one unique input index per line in
`indices.txt` and gzip inputs. Use a clean checkout of the consumer pin for
the Python reference. Both runs disable network access in the worker and use
automatic language selection and the original URL.

```sh
python compare_corpus.py python /path/to/pin urls.txt pages indices.txt python.tsv --workers 3
python compare_corpus.py rust .. urls.txt pages indices.txt rust.tsv --workers 3
```

Check equal indices and HTML hashes before comparing output hashes or timings.
The per-page times include Article construction and parsing, excluding reads.
The pinned fork also processes additional metadata. RSS is a per-worker
high-water mark in the units returned by the operating system. Keep all URL
lists, page snapshots, and result files outside version control.

When iterating on misses, freeze the original Python-only and both-empty
indices before editing. Replay both groups, then compare the full corpus
against the previous Rust build. Check bodies that became empty, large length
changes, lost exact matches, and new text on controls. Compare actual paragraphs
against the corresponding story region. Either parser can select a link list,
promotion or incomplete preview. A corpus used to tune extraction is a
development benchmark and cannot establish general accuracy.

For the combined installation, pass `bundled /path/to/installed` in place
of `rust ..`. Use `python parity.py python.tsv rust.tsv` to check input
identity and exact agreement. To score a review, append
`--review sample.ids decisions.tsv`. Freeze one index per line before
reviewing. The tab-separated header is `index expected actual body evidence`
with the two body SHA-256 values, a verdict and a short reason. Use
`same` for equivalent facts, `missing` or `extra` relative to Python,
`different` for conflicting content, and `uncertain` for unresolved cases.
Only confirmed `dead`, `promo` and `dynamic` cases leave the denominator.
Joint scores require matching titles and dates alongside equivalent
nonempty bodies. Report language agreement separately.

### Checking the caller's saved-HTML retry

For both runs append `--caller-languages languages.txt` to the comparison
commands above. Put one language per URL in the same order as the URL
list. The first two characters are passed to Article. Only an empty body
triggers a second parse with a new Article and the same language-attribute
removal used by the scraper. Exceptions remain visible. No HTTP requests
or proxy retries are made. The extra columns contain a URL digest, requested
language and parse attempt count. The comparison rejects different URLs or
language settings in this mode and reports the retry transitions. Historical
files from automatic language mode only establish HTML identity. Keep their
original URL list with them. A date agreement includes two absent dates.
Check missing dates separately when assessing publication windows.

Within the reviewed sample, divide `joint_all` by `eligible` for equal
article facts, exact title, ISO timestamp and language. This counts
`joint_both_dates_absent` rows with no date in either result. The separate
`retained_*` counts use `reference_nonempty` as their denominator and
accept additional information in the candidate. A candidate-only recovery
never contributes to either numerator. Keep uncertain cases in the
denominator and report the number and reasons for exclusions.
