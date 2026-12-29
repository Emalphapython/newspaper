# R30U · Preserve the public story across layout changes

Python remains primary. This revision runs on the same input as the Python
parser. It adds no downloads or publisher rules. Raw HTML capture stays off.
R30T at `b0f5365b5c260dc1a91a990d5f14f5e9337535dd` is the comparator.

## What a reader gains

| Case | R30T → R30U characters | What changed |
| --- | ---: | --- |
| German financial markets | 491 → 4,327 | The visible report now includes the current gold and Bitcoin selloff, ETF flows and analyst expectations. The shorter version gave historical Bitcoin context. |
| Polish growth outlook | 329 → 531 | The lead restores the economist's roughly 3% GDP growth forecast for 2027. The ECB question remains. |
| Mumbai precious metals | 1,723 → 1,977 | Four prior-day gold and silver prices now keep their date, quantities and units. |
| French employment | 601 → 288 | The public lead names the downturn and employment losses. A clipped restricted block previously displaced it. |
| Polish used cars | 1,422 → 1,696 | The introduction returns. The substantive recommendation is unchanged. |
| Restricted market report | 111 → 0 | An unrelated S&P 500 widget previously passed for a story. The empty result allows a retry. |

The four prices are for December 28. Neither result supplies the December 29
city comparison promised by the headline. The saved page has external
embeds. This replay did not fetch them. The source's inconsistent date in
the introduction remains. Neither Polish example proves recovery of the
rest of a subscription article.

## How it works

* A different social title can be an alternative headline. Check that the
  publisher identifies the same public article and that its visible
  paragraphs include the selected report. Keep independent stories apart.
* A headline, a public introduction and a body can sit in separate sections.
  Use matching visible text, article identity and structured declarations.
  Exclude explicitly restricted blocks without deleting their metadata
  or cutting words out of a sentence. Layout labels alone cannot establish
  that a paragraph is restricted.
* Associate a compact list of prices with the selected heading and adjacent
  reporting. Retain group titles. Leave the original selection alone when
  the units, timing, owner, corrections or meaning of a number are unclear.

## Replay evidence

| Previously saved inputs | URL + HTML + language | URLs | Digests | Text changed | R30T with text | R30U with text |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Earlier sample including targeted misses | 4,047 | 1,886 | 3,635 | 4 | 3,112 | 3,111 |
| Additional diagnostic replays | 544 | 379 | 532 | 2 | 426 | 426 |

The restricted dashboard changed the rendering diagnosis to blocked.
All compared titles, dates, languages and API discovery flags stayed the
same. The other 4,585 results were identical on the compared fields.
Three independent AI reviewers evaluated all six changed pairs with
randomized positions and masked engine names. All favored R30U on four,
judged one equivalent and found no usable report on the dashboard case.
On the French page, the clipped section had historical figures of interest.
Those remain excluded under its explicit access declaration.

These are regression checks on selected evidence. The sample includes
repeated URLs and development cases. It cannot establish a population
accuracy rate, prove retention per language or certify a primary switch.

## Matched in-process benchmark

Both workers used the Python Article API with the same 1,035 sampled URLs,
1,033 exact HTML digests, language settings and three passes in alternating
blocks on macOS ARM64. The sample is drawn by URL hash, excluding the
additional targeted misses. Times cover article construction, set_html,
parse and reading the fields. Downloads and storage are excluded. The
Python fork was pinned at `426c926753534c76cb5a681c6e7fec89212f79d3`.
Every execution matched its own reference for title, text and date.

| Median across passes, except memory | Python fork | R30U wheel |
| --- | ---: | ---: |
| Parses per second | 17.79 | 291.00 |
| CPU time per input | 56.20 ms | 3.44 ms |
| 95th percentile latency | 152.61 ms | 8.83 ms |
| Peak resident memory over all passes | 249.9 MiB | 67.4 MiB |

The ratio of median throughputs was **16.36×**. Across all executions
the pooled speedup was 15.84×. CPU time per input fell 93.9% and peak
worker memory fell 73.0%. At warmup the Rust worker used more memory
(56.5 MiB versus 47.7 MiB). These figures measure local parsing through
the Python binding. The paired production shadow runs an additional CLI.

On the first pass 921 URLs returned text in both, 69 only in R30U, 14
only in Python and 31 in neither. These counts describe coverage only.

## Reproduction and remaining gaps

From `rust/`, run `cargo test --locked --test alternate_sections --test
compact_prices --test declared_restriction --test paired_intro` for
synthetic ownership, qualification, correction and access cases. They
exercise failures seen before the change and in early drafts. The initial
draft lost two public bodies near a header widget, attached the wrong
period to some synthetic prices and merged digits around edited text.
The corrected version passes the control cases.

Formatting, workspace Clippy with warnings denied, all 1,422 workspace
tests, release build, Python feature check, 30 wheel tests, Python rollback
and the local shadow CLI smoke test passed. The Linux binary must also pass
the pinned workflow's smoke test before rollout.

The monitoring run found short previews on several subscription URLs.
Their original HTML is unavailable. Earlier saved layouts explicitly
restricted further paragraphs, which is suggestive but cannot establish
the cause on these new URLs. Separately, a public syndicated story and
reports split across editor blocks still lose substantial content.
These remain open follow-ups. Keep Python primary pending independent
evidence on unseen articles across all required languages.
