# R30W · Keep the current story when a layout label is misleading

Python remains primary. The shadow uses the scraper's existing response.
Raw capture is off. No new database writes, publisher requests, browser,
proxy or JavaScript evaluation are involved. R30V at
`a43e126f63cf9815abe43fd17ea3563701e98e23` is the comparator.

## What changed for readers

A wrapper named “Related”, “SHARE”, “byline” or “menu” can contain the
article. The previous parser could treat lowercase and uppercase versions
of the same class differently. The new parser checks the structure,
headline, owner and surrounding text before allowing these blocks to
compete. A short correction can invalidate several longer paragraphs.
Do not score a different edition as the current report just because its
headline also matches.

A lead can score below the threshold set by much longer body paragraphs.
The page description may corroborate an adjacent, public opening.
Lists can also start before the first paragraph that scores well. Keep
visible rows and their headings together. Structured data may confirm a
question list but cannot supply missing answer text. No publisher names
or page URLs select a rule.

| Example | R30V characters | R30W characters | What the reader gains |
| --- | ---: | ---: | --- |
| Pension payments, Spanish | 6,086 | 6,527 | Eligibility and nine payment dates for ID numbers ending in 0 through 8 |
| Holidays, Spanish | 1,576 | 1,712 | January 1, March 25 and 26, and May 1 complete the list of 16 |
| Arrest report, French | 2,103 | 2,281 | Ages 16–21 and the reported circumstances of the arrests |
| Share dilution, English, later copy | 7,514 | 9,224 | Five questions, including how a sale of existing shares differs from issuing new ones |

The French preview cuts off where the publisher ends the public
paragraph. The archived Python and R30W text match exactly. The visible
continuation is a subscription notice. The Spanish additions are also in
the matched Python outputs. The three Chinese bodies now match Python
exactly. Python returned no text on all 12 versions
of the Urdu article. Both Rust revisions already had the reporting.
The English explainer is an offline diagnostic.
It cannot verify the original production request.

## Evidence

| Input set | Parser inputs | URLs | HTML digests | Changed bodies | With text in both revisions |
| --- | ---: | ---: | ---: | ---: | ---: |
| Earlier production sample plus targeted misses | 4,047 | 1,886 | 3,635 | 18 | 3,111 |
| Other saved diagnostics | 544 | 379 | 532 | 1 | 426 |

The 19 changes reduce to eight distinct pairs of story outputs. Twelve
versions of the same Urdu article count once. Three independent AI
reviewers saw all eight in randomized order with the version names
hidden. All three rated the four examples above as meaningful gains.
Three Chinese articles and the Urdu report repeated facts in their
recovered summaries. Reviewers rated those four equivalent. The reviewers
share a model family. No independent human labels were collected.

All previous paragraphs remain in order in the changed bodies. A separate
HTML reader found all 45 additional passages in order outside scripts,
forms, menus and hidden elements checked by the reader. This is a textual
cross-check. It does not simulate a browser or establish every fact as true.
The remaining 4,572 saved results matched on all compared fields. No title,
date, language, rendering decision or API discovery flag changed.

## Combined check since R30R

We verified the input keys and matched each revision's output digest to
the next revision's starting digest on all 4,591 inputs. R30W differed
from R30R on 69. Nineteen differed only in spacing. The remaining 50
represented 32 distinct pairs of outputs for the same URL. Three fresh
AI reviewers compared all 32 with the versions masked.

| Unanimous assessment | Earlier production inputs, distinct pairs | Other diagnostics, distinct pairs |
| --- | ---: | ---: |
| More reporting or better story identity in R30W | 15 | 4 |
| Equivalent usable reporting | 7 | 2 |
| More reporting or better story identity in R30R | 0 | 0 |
| Neither usable | 2 | 0 |
| Reviewers disagreed | 1 | 1 |

The public French employment lead reports job losses. One reviewer
preferred the historical figures in the old, clipped restricted section.
On a Korean bank story reviewers differed over the importance of the
restored direct response. Both outputs on a gold price story lack the
current city comparison even though R30W recovered prior-day prices
and their date. One improved concert listing may be outside the target
sample. These are targeted comparisons of outputs. They cannot measure
the rate of correct reporting across live traffic.

## Verification

Run from `rust/` with the lock file in place.

```sh
cargo test --locked --test cased_layout --test layout_recovery --test schedule_rows --test adjacent_summary --test report_faq
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --release --locked
cargo check --locked --features python
```

The full workspace passed 1,495 tests with zero failures or ignored
tests. The built wheel passed its import check and 30 compatibility tests.
The paired CLI passed its own smoke checks. The four new suites reproduced
11 failures on R30V before the first fixes. Subsequent tests failed on
intermediate drafts and passed after fixes. Among them were a byline that
hid the story, an old rate that overrode a short Korean correction and
a hidden digit that changed a percentage. A draft also reduced an Arabic
analysis from 9,858 characters to 97 by mistaking a timestamp for a story.
The final field digest matches R30V exactly on that input.

Additional offline stress tests exercised 6,252 synthetic checks across
6,203 distinct inputs. A separate check for lost current sentences caught
18 losses missed by the original pass count on an earlier draft. It
found none on the final build. These checks vary a small number of layouts
and do not estimate production quality.

* 4,796 previously correct bodies kept all expected facts. Another 785
  checks now meet that standard, including cases where stale copy
  previously contradicted the reporting.
* 416 appropriate empty responses remained empty. In 60 cases the parser
  stopped returning stale copy and left a retry available. Sixteen of
  those cases have ambiguous ownership.
* Of 195 other cases, 90 stayed empty, 42 stayed partial and 48 retained
  the wrong version of one synthetic story with duplicate headlines.
  The remaining 15 changed from an incorrect answer to an empty result.
* A separate set of 250 lead and FAQ probes passed. Other controls
  exercised corrections, date order and multilingual story boundaries.
  Six of 24 credit and visibility controls passed by returning empty.
  A retry is not an extraction success.

In a targeted performance check, verifying an unmarked opening once
per document reduced the median cost of a synthetic 24-paragraph story
with 32 teaser cards from 2.33 ms in an intermediate build to 0.29 ms.
The paired outputs were identical in 80 timed repetitions.

## Parsing cost

Both workers used the Python Article API with the same 1,035 sampled URLs,
1,033 exact HTML digests, language settings and three passes in alternating
blocks on macOS ARM64. The sample is drawn by URL hash, excluding the
additional targeted misses. Times cover article construction, set_html,
parse and reading the fields. Downloads and storage are excluded. The
Python fork was pinned at `426c926753534c76cb5a681c6e7fec89212f79d3`.
Every execution matched its own reference for title, text and date.

| Median across passes, except memory | Python fork | R30W wheel |
| --- | ---: | ---: |
| Parses per second | 17.83 | 289.90 |
| CPU time per input | 56.08 ms | 3.45 ms |
| 95th percentile latency | 150.56 ms | 8.83 ms |
| Peak resident memory over all passes | 253.9 MiB | 96.9 MiB |

The ratio of median throughputs was **16.26×**. Across all executions
the pooled speedup was 15.83×. CPU time per input fell 93.8% and peak
worker memory fell 61.8%. At warmup the Rust worker used more memory
(56.8 MiB versus 47.7 MiB). These figures measure local parsing through
the Python binding. The paired production shadow runs an additional CLI.

On the first pass 921 URLs returned text in both, 69 only in R30W, 14
only in Python and 31 in neither. These counts describe coverage only.

## Limits and rollout

Keep Python primary. The original four R30R pages were never archived.
Tests can reproduce the observed symptoms but cannot certify those pages.
The sample here was used for development. New independent, source-based
reviews are still needed for each language before a switch.

Unmarked openings with local styles or disputed ownership can stay
unrecovered. A short closing quote can be omitted and an unmarked
correction inside a disclaimer can still be missed. The parser lacks
computed styles. A saved video page still returns off-topic copy from
the publisher's own video description. Replacing every description
that lacks headline words also erased a valid safety fact in a control.

An extra source audit identified two remaining public omissions in
the saved material, a timeline with missing years and a qualification
beneath a benefits table. Separately, some large differences with Python
involved explicitly restricted material. On one such page the parser
still returns other paragraphs from the restricted section. This release
does not establish complete access classification.

The paired trial remains scheduled to end on December 31 at 05:45 Nepal
time. Verify the new engine separately after the first eligible job.
Rollback uses the preceding R30V image only when the current image is
still the R30W candidate.
