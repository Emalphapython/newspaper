# R30T · Keep the report, the figures and the correction

Python remains primary. This revision changes the Rust parser on already
downloaded HTML. Raw capture stays off. The scraper still controls fetching
and retries, including retries on empty text.

## Why text presence missed the problem

The previous shadow could return a full article about the wrong topic,
or keep a calendar while losing the forecast above it. On a Korean page it
lost a central bank's direct response to a minister because the quotation
was a link. In each case the caller already had text and would not retry.

| Layout | What a reader gains |
| --- | --- |
| Multiple stories in one feed | The requested $26 billion Damascus project, including owners' objections, instead of a central bank interview |
| A calendar after a lead | Korean trade figures including an 83.5% increase, alongside the daily schedule |
| A compact market update | The Hang Seng Tech decline of 2% and the broader index decline of 0.69% alongside an existing disclaimer |
| Lists and split paragraphs | All eight Turkish price targets and weights, plus the economic forecasts. The Spanish report regains a projected 0.5% contraction and a surprise rate increase |
| A link inside a report | The bank's distinction between answering a survey and receiving notice of a possible move |
| Sections behind a public expansion control | French candidate profiles and withdrawals before the original conclusion |

## Selection rules

* Compare visible link text with the surrounding words. Indentation should
  never let a dated list of links replace a report. A company link with a
  price change and a linked quotation can carry the most important fact.
* Check the requested URL, article boundaries and the publisher's own record
  before joining separate sections. Preserve the order of figures and
  corrections. Keep the prior selection when the owner is disputed.
* A named template or a simple show-more control can continue a public
  article. Require matching ordered text in the declared article body.
  The expansion check recognizes a narrow static display change with one
  control and one panel. It executes no JavaScript. Different controls,
  ambiguous assignments and conflicting access declarations can still
  leave an incomplete article.
* A separate event's details should not displace the selected event. A
  program spanning several dates can itself be the subject.

These rules use no publisher domains, page IDs, selectors tied to a site,
or named issuers. Extra ads or disclaimers can survive. There is no new
download, browser, paid service or dependency.

## What changed on identical inputs

Compare with R30S at `26bc3e84d1abe0a59e7755ed9b3dc5790ee9edd6`.
A replay input is one HTML digest, requested URL and language setting.

| Existing evidence | Inputs | URLs | HTML digests | Changed bodies | Bodies present in each build |
| --- | ---: | ---: | ---: | ---: | ---: |
| Prior sample including extra misses | 4,047 | 1,886 | 3,635 | 37 | 3,112 |
| Separate diagnostic replays | 544 | 379 | 532 | 3 | 426 |

No input changed between empty and nonempty. No other compared field
changed. Nineteen of the 40 changes affected only spacing on six URLs.
These can still matter. In one buyback notice the digit starting item 3
was attached to the preceding 1,601,000 shares. The new result puts the
next item on a separate line.

The other 21 changes reduced to 15 distinct pairs after grouping repeats
by URL, titles and bodies. Three independent AI reviewers saw both versions
of each pair in randomized order with no parser names, using the URL path
and titles to judge story identity. All three preferred R30T on ten pairs.
Two preferred R30T on a Korean clarification and one considered it a tie.
All agreed on three ties and one promotion with no usable reporting.
No reviewer preferred R30S. One of the ten unanimous preferences was a
concert listing with a date and entry terms. Keep it outside the news gains.

The review measures changes on selected examples. These cases were used
in development, the reviewers had no original pages, and all three used
the same model family. This is regression evidence. It cannot establish
production identity or multilingual retention. The four earlier unarchived
incidents remain unverified on their original inputs.

## Cost through the existing Article interface

Both workers used the Python Article API with the same 1,035 sampled URLs,
1,033 exact HTML digests, language settings and three passes in alternating
blocks on macOS ARM64. The sample is drawn by URL hash, excluding the
additional targeted misses. Times cover article construction, set_html,
parse and reading the fields. Downloads and storage are excluded. The
Python fork was pinned at `426c926753534c76cb5a681c6e7fec89212f79d3`.
Every execution matched its own reference for title, text and date.

| Median across passes, except memory | Python fork | R30T wheel |
| --- | ---: | ---: |
| Parses per second | 17.83 | 294.94 |
| CPU time per input | 56.08 ms | 3.39 ms |
| 95th percentile latency | 151.10 ms | 8.61 ms |
| Peak resident memory over all passes | 265.5 MiB | 89.3 MiB |

The ratio of median throughputs was **16.54×**. Across all executions
the pooled speedup was 16.04×. CPU time per input fell 94.0% and peak
worker memory fell 66.4%. At warmup the Rust worker used more memory
(56.6 MiB versus 47.7 MiB). These figures measure local parsing through
the Python binding. The paired production shadow runs an additional CLI.

On the first pass 922 URLs returned text in both, 69 only in R30T, 13
only in Python and 31 in neither. These counts describe coverage only.

## Checks and limits

The focused suites cover linked denials, standalone prices, revised
forecasts, cancellations, conflicting owners, hidden markup and literal
number boundaries. Earlier drafts allowed a competing list to displace
prose and lost short updates. The final comparison raised no regression
signals on 712 synthetic variations. A separate set of 60 focused controls
passed. These are stress checks on specific risks.

A separate Japanese, Chinese and Korean challenge from R30S was unchanged.
Of 66 synthetic reports with sparse layout evidence, 42 were recovered and
24 missed. Two of 48 deliberate contradictions survived. Both repeated a
Korean headline and then denied it. A real correction can have the same
shape, so a blanket rejection of denials would lose reporting.

All 1,390 Rust tests passed, with none ignored. Formatting, Clippy, release
build and the Python feature check passed. The installed wheel passed 30
API, compatibility and offline tests and a saved-page rollback exercise.
These checks leave the broader Python API and final publication dates
outside the scope of the extraction claim.

Run from the Rust crate with the locked dependencies.

```sh
cargo test --locked --test brief_selection --test confirmed_sections --test event_details \
  --test expanded_sections --test lazy_report --test schedule_context \
  --test stream_permalink --test stream_spacing
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --release --locked
cargo check --features python --locked
```

**HOLD for primary replacement.** A soybean video page still yields
unrelated poultry text. The site's visible description contains the
poultry copy under the matching video title and URL. The on-topic summary
is only in head metadata. Python extracted consent text. Treat this as a
story identity risk even though there was no Python reporting to retain.
Other open cases include missing price comparisons, a sectioned article
with two valid headlines and a clipped subscriber block that displaces a
public lead. Independent source evidence is still required across languages. Use the paired shadow to identify the
next losses. Keep the existing collection deadline.
