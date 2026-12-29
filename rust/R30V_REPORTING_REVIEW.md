# R30V · Keep the same story across layout changes

Python still makes all production decisions. The paired shadow reads the
same input and has no independent fetch path. Raw capture stays off.
The comparator is R30U at `964727c75cd6db87f854f53391eeb74ab177b129`.

## What changed for a reader

The character counts below describe the size of each example. Reviewers
judged facts, qualifications, ownership and table relationships.

| Saved case | Python fork | R30U | R30V | Reporting recovered |
| --- | ---: | ---: | ---: | --- |
| Public syndicated report, one sampled version | 9,808 | 330 | 10,690 | A clipped opening became a 40-paragraph account with the reported events, allegations, later responses and opposing views. |
| Equity placement explainer, later copy | 4,664 | 2,571 | 7,514 | Restored the issue mechanics, regulatory limits, calculation examples and the distinction between a capital increase and ownership dilution. |
| Australian tax bill, later copy | 766 | 973 | 3,284 | Restored the projected $3.1 billion in relief, dates, thresholds and estimates for businesses, clinics and schools. These are proposals. |

On the explainer, R30V still misses the closing questions, including
when a sale by an existing owner leaves the total share count unchanged.
The main financial tables survived. The syndicated text includes a
newsletter prompt and the explainer has a trading platform promotion.
Treat the added reporting as a gain and keep the missing qualification open.

## How the selection works

* Two adjacent sections declaring the same article body can use different
  visual layouts. Require one identified story and account for each visible
  passage in order. A longer adjacent report with its own address can
  otherwise win on volume alone. The competing story and correction cases
  are synthetic controls.
* In a multi-editor post, keep the opening, headings, table labels, units
  and short qualifications around the selected editor. Check the supplied
  text against the DOM, including local styles that hide edited words.
  A linked source alone cannot displace a correction.
* A publisher can credit a syndicated source as canonical. Verify the
  edition, public declarations, story identity, headline and exact
  paragraph text. Check a separate byline against the article's declared
  author. Reject an inconsistent assignment or a hidden numeric edit.
  Only literal data is read and no site names are used for routing.

## Evidence

| Saved set | Inputs | URLs | HTML digests | Changed bodies | R30U with text | R30V with text |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Earlier production sample with targeted misses | 4,047 | 1,886 | 3,635 | 2 | 3,111 | 3,111 |
| Additional offline diagnostics | 544 | 379 | 532 | 2 | 426 | 426 |

The four changed outputs represent three stories. Two archived versions
of the same report changed in the production sample. The other two changes
were on later copies of pages, so they cannot prove recovery on the
original production requests. Each engine received the same saved input.
The other 4,587 outputs were unchanged on the compared fields. Titles,
dates, language, rendering status, reasons and API discovery outcomes were
unchanged throughout.

An independent source reader recorded key facts before the output
reviews. Three separate AI reviewers compared masked pairs with shuffled
positions, with access to a source key or normalized page text. All three
preferred R30V in each case and all flagged the incomplete explainer.
They share a model family. The examples were used during development and
do not measure unseen retention or population-wide accuracy.

## Matched in-process benchmark

Both workers used the Python Article API with the same 1,035 sampled URLs,
1,033 exact HTML digests, language settings and three passes in alternating
blocks on macOS ARM64. The sample is drawn by URL hash, excluding the
additional targeted misses. Times cover article construction, set_html,
parse and reading the fields. Downloads and storage are excluded. The
Python fork was pinned at `426c926753534c76cb5a681c6e7fec89212f79d3`.
Every execution matched its own reference for title, text and date.

| Median across passes, except memory | Python fork | R30V wheel |
| --- | ---: | ---: |
| Parses per second | 17.72 | 288.93 |
| CPU time per input | 56.39 ms | 3.46 ms |
| 95th percentile latency | 151.33 ms | 8.83 ms |
| Peak resident memory over all passes | 250.8 MiB | 78.0 MiB |

The ratio of median throughputs was **16.30×**. Across all executions
the pooled speedup was 15.82×. CPU time per input fell 93.9% and peak
worker memory fell 68.9%. At warmup the Rust worker used more memory
(56.4 MiB versus 47.9 MiB). These figures measure local parsing through
the Python binding. The paired production shadow runs an additional CLI.

On the first pass 921 URLs returned text in both, 69 only in R30V, 14
only in Python and 31 in neither. These counts describe coverage only.

## Checks and limits

From `rust/`, run the focused tests with

```sh
cargo test --locked --test paired_sections --test post_widgets \
  --test public_credit --test fusion_story --test public_sections
```

Regression tests cover silent changes to amounts and negation, foreign
addresses, earlier versions, hidden edits, interrupted corrections,
competing captions, and conflicting access or publication data. Red
controls failed on the prior parser or an intermediate draft. Workspace
formatting, Clippy with warnings denied, 1,453 tests, the release build,
the Python feature, 30 wheel tests, Python rollback and local CLI smoke
checks passed. The Linux executable has a separate workflow smoke test.

**HOLD for primary replacement.** A new edition needs independent,
candidate-specific evidence in every required language. This revision
does not resolve all short subscription previews, ambiguous stories with
no ownership boundary, unavailable external content or conflicting page
summaries. Local CSS checks are bounded and do not implement a browser.
The observed gains do not establish recovery of the four earlier incidents
whose exact HTML was unavailable. Keep the existing paired deadline.
