# R30S · Recover the right column

Python remains the production parser. This is a candidate for the paired
shadow only. It changes parsing of already downloaded pages, without any
publisher rules, new requests, JavaScript, proxy calls or storage changes.

## What failed

A class such as `related`, `share` or a compound footer name sometimes
describes the layout around a report. Dropping the complete subtree can
leave a headline, reading control or author credit in place of the story.
Empty text matters because the scraper can retry it. A short nonempty result
can conceal the loss.

The four R30R incidents had paired output and fingerprints only. Reconstructed
layouts reproduced the wrong headline, control, credit and shortened forecast
on the previous parser. The new parser retained the reports using both
`related` and `share` in the reconstruction. The forecast includes both
22.3% and 5.2%. These tests cannot establish how those live pages were marked
up or show that their production outputs have been repaired.

## How the parser decides

* Verify the heading and identify the column containing the reporting.
  Reject a conflicting owner, linked recommendation, hidden text or a
  restriction. Existing visibility checks still apply to every child.
* A separate, longer column needs evidence that it has its own heading
  and subject. A single heading within the selected article can introduce
  the next section of the same story.
* Rejoin unspaced opening paragraphs only when the adjacent report and
  headline confirm their ownership. Word counts based on spaces missed
  important figures in Japanese and Chinese.
* Preserve a reported fact in a credit. A complete reading control or dated
  credit by itself should leave the caller free to retry. A generic ad class
  remains insufficient reason to discard the report.

### Article boundaries

Two same-looking columns can be one article split around an ad. Check that
there is a single headline consistent with the page title. Walk the visible
paragraphs in order and keep each once. A link to an older edition can explain
repeated background, while a matching lead, a continuation link or a different
view of the same URL can indicate the same story. Prefer the current headline
when the older edition is independently addressed. Preserve short decisions
even when a longer, related story repeats the headline.

For an introduction outside the winning column, check its position, author
and title evidence and the selected body's first two paragraphs. Each new
recovery path checks the page's declared restrictions. A hidden widget only
affects the widget. Ambiguous pages can still contain teasers or lose copy.
No publisher name or hostname participates in the new rules.

## Quality checks

These are deliberately challenging synthetic inputs. The reference is R30R.
The suites include related variants and translations. Reviewers froze several
sets before seeing either parser output. Once a failure guided an edit, its
result became regression evidence. Do not pool these denominators or use them
to estimate production quality.

| Offline check | R30R | R30S |
| --- | ---: | ---: |
| Reports with required facts in the 16-language development set | 130/199 | 198/199 |
| Retry controls left empty in that set | 52/52 | 52/52 |
| Report cases including unspaced leads | 46/48 | 48/48 |
| Briefs and controls with all facts in a competing-column set | 39/45 | 45/45 |
| Earlier editions, introductions and qualifications in 18 languages | 52/72 | 72/72 |
| Seven-language financial set, plain and variant layouts | 33/42 | 42/42 |
| Required facts in those same 42 layouts | 111/126 | 126/126 |

The last set has 21 stories with two layouts per story. Three layouts kept
a rail teaser in both versions. Five of the 45 competing-column inputs still
included some competing text. In the 18-language set, four of eight excluded
controls (two dead pages, two promotions) still yielded text in both versions.
Dates were outside these body scores. An English warning that paraphrases its
headline inside a sharing block and an exploratory subheading variation still
lost reporting. A bare generic label alone does not establish ownership.

A separate probe of 248 synthetic variations raised six flags. Each expected
a real article to be removed solely because its class also included an ad
label. The agreed policy accepts these reports. The parser still checks
explicit sponsored slots, hidden nodes and ownership. No existing test was
removed. Seven adversarial cases failed on an early draft and now pass.
They include a water-quality follow-up, short current figures and a
rewritten headline. Additional regression cases check these patterns with alternate
addresses, explicit visibility and access declarations.

## Archived inputs

The R30R first window contained 1,090 paired parsing attempts on 881 URLs.
The two parsers received the same HTML on each attempt. Four incidents
motivated this work. One headline selection replaced a pipeline story with
an unrelated constitutional story. A housing report became a reading
control, a political report became a byline and an investment report lost
the forecast slowdown. The original markup for these four was unavailable.

| Matched replay | HTML fingerprints | URLs | Input combinations | Body changes vs R30R |
| --- | ---: | ---: | ---: | ---: |
| Earlier time-limited sample plus misses | 3,635 | 1,886 | 4,047 | 1 |
| Separate diagnostic set | 532 | 379 | 544 | 0 |

Count each distinct HTML, URL and language combination once within the
first set. Both revisions returned a body on 3,112/4,047 combinations.
The one changed body was an Arabic analysis of international law. An
independent masked review matched R30S's 30 paragraphs and seven headings
to the source in order. R30R and the paired Python result contained only
unrelated headlines (97 and 103 characters respectively). R30S returned
9,858 characters. That is one verified recovery in old saved evidence.
The other recorded fields were unchanged. The sample includes targeted
misses and cannot estimate the live rate of reporting loss.

The indiscriminate alternative changed 142/4,047 rows and produced 48 new
nonempty bodies. Inspecting the differences exposed publisher contact
details, copyright notices, restricted copy and an unrelated market story
under a rates headline. Nonempty results alone would have overstated the gain.

### What a complete removal of layout filtering would cost

Three independent reviewers compared the previous parser with an experiment
that bypassed the layout exclusions. They used randomized A/B labels and
judged the output against the headline and URL. The 142 changed combinations
reduced to 78 distinct title and body pairs. Six pairs went to all three
reviewers, who agreed on the verdict in each case. The other 72 each went
to one reviewer. The reviewers could see the text, but could not verify the
whole source from these pairs.

| Which output kept the reporting? | Distinct comparisons |
| --- | ---: |
| Layout filtering off | 15 |
| R30R | 14 |
| Both kept it | 22 |
| Neither supplied usable reporting | 27 |

Rechecking the 15 against the saved pages revealed 12 with explicit
subscription or access declarations, one marked metered and one video
caption that repeated the headline. Access flags alone cannot tell us which
individual excerpts were public. The remaining gain was the Arabic analysis
recovered here. On the loss side, seven Hindi reports became app promotions,
six Arabic pages switched to other stories and one Spanish health report
lost the target story. The input language can differ from the text language.

### Where the evidence is weak

We also made deliberately sparse pages with the title in a heading and
the text in a separate element whose only class was `related`. Of 761
reconstructions that returned at least three long paragraphs without that
label, 54 retained the identical output with it. The remaining 707 retained
fewer than three matching paragraphs. These stripped-down pages omit nearly
all ownership evidence, so this stress test measures a limitation of the
fallback. It is a poor proxy for the frequency of that layout in production.
An unrelated story on the same subject can look equally plausible.
The test with a different story behind the same heading used 510 pairs
and three placements per pair. Two placements of one pair retained a
subscription message. Further relaxation needs better evidence than a
long block of text.

### Wider review of R30R differences

Three reviewers examined 63 flagged pairs from the 881-URL window,
one review per pair with parser names masked. Selection targeted short
Rust results, changed numbers or low overlap. Python preserved more
reporting in 31 cases, including the four that prompted this change.
R30R preserved more in 18. Six were comparable, seven had no usable
winner and one remained unclear. Examples of Python advantages included
a missing denial of a union claim and inflation risks in a positive
economic summary. Rust sometimes preserved financial reporting where
Python returned a disclosure.

None of these 63 HTML fingerprints matched the available replay sets.
These are leads for investigation on new traffic. They cannot establish
that a particular filter caused the loss, or how R30S would have performed.
The selection deliberately overrepresents cases where Rust returned less.

### Separating story identity from word count

A headline and a long block alone can be misleading. In 34 earlier samples,
the first paragraph of the Python result matched the page description.
We reconstructed each story with a matching title, URL, article type and
description. Both `related` and `share` variants preserved all 34 reference
outputs. Changing the paragraphs to another story produced 68 empty results
in 68 tests. A separate set placed competing reporting below the lead.
All 20 cases with a boundary excluded the other story. A case with no
boundary included it. Reconstructed examples measure sensitivity to layout.
They cannot count as additional recovered production articles.

In a first test of short decisions, the parser kept all 14 matching
reports and rejected all 14 that reversed the decision. It passed the
other seven variations on those 14 decisions. A harder Japanese, Korean
and Chinese test used 114 variants without a clear boundary. R30S kept
42 of 66 valid reports and accepted two of 48 contradictions. The two
failures repeated one Korean headline verbatim before denying the claim,
once under each label. The missed cases included paraphrases, synonyms,
corrections and paragraphs that put the previous value first. R30R
discarded all 114. Twelve reference controls and twelve controls for
story ownership behaved as expected on R30S. These results warrant
further review of quotations and corrections before any primary switch.

An independent reviewer repeated 70 publication and ownership checks
on the final native test build. All 26 public controls retained the
report. The 44 restricted or conflicting examples stayed empty. Separate
checks distinguished a changed day in a market update, a negative sign
and a decimal point in the headline percentage.

### What returned text in the performance sample

| Body present on the first pass | URLs |
| --- | ---: |
| Both | 922 |
| Only R30S | 69 |
| Only Python | 13 |
| Neither | 31 |

Of the 13 Python-only results, eight were noise and five had potentially
useful excerpts. Three came from pages with crawler-only material and
two from pages with hidden application data. We could not establish which
fragments were publicly available. The parser keeps the access checks.
Neither text presence nor agreement with Python establishes article identity.

## In-process performance

The URL sample contained 1,035 URLs and 1,033 distinct HTML fingerprints.
One warmed, single-process worker per engine parsed the same inputs three
times on macOS ARM64. The table shows the median pass for rates and times
and the peak across all passes for memory. The speed ratio divides the
two median throughputs.

| Measurement | Pinned Python | R30S wheel |
| --- | ---: | ---: |
| Parses per second | 17.82 | 299.76 |
| CPU time per input | 56.12 ms | 3.34 ms |
| 95th percentile latency | 149.19 ms | 8.58 ms |
| Peak resident memory | 273.5 MiB | 102.1 MiB |

This gives 16.82× throughput, 94.1% less CPU time per input
and 62.7% lower peak memory in this run. The Rust worker
used more memory at warmup, 56.5 MiB against 47.8 MiB. Pooling all three
passes gave 16.27× throughput. The individual speed ratios were 15.27×,
16.86× and 16.81×. The comparison
uses the Python Article API in both workers. The production shadow
uses a separate CLI, so this measurement cannot predict total production
resources while both engines are running.

Every one of the 3,105 pairs passed input and per-engine output checks.
In the subset where both produced a body, the rate ratio was
17.21× on 922 URLs.
Check correctness separately from throughput. The worker timed each
engine's own output, including empty and incomplete results.

### Cost versus R30R

Some pages take longer. In a separate native replay of 4,047 inputs,
measured parse time summed to 16.483 seconds for R30S and 16.189 for R30R.
That single interleaved run is a diagnostic, with other work running.
In an isolated synthetic test, 480 ordinary paragraphs took about 2.6 ms
in both. A wrapped version took 10.4 ms versus 3.0 ms, recovering 72,308
characters from a previously empty result. A feed with 768 linked headings
took 10.2 ms versus 2.3 ms for the same output. Page-level checks are
cached per parse. Repeated elements and ambiguous wrappers remain worth
profiling on live traffic.

## Verification

All 1,327 workspace tests passed across 319 targets with no ignored
tests. Formatting, Clippy with warnings denied, release compilation,
the Python feature and the bundled wheel check passed. The wheel also
passed 30 API, compatibility and offline-state tests. A separate saved-page
check verified switching engines. These checks cover extraction and
the tested caller path. They do not establish parity for every Python API
or for all publication dates.

## Reproduction

Run these commands from the Rust crate. The examples are invented, offline
and independent of publisher markup.

```sh
cargo test --locked --test layout_recovery --test non_story --test compact_leads --test brief_column \
  --test layout_safeguards --test paired_sections --test detached_lead --test edition_identity
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --release --locked
cargo check --features python --locked
```

## Evidence boundaries

Compare against the R30R source at `8713fe73e27118beb5499ac1034189ca5d06707f`.
The diagnostic inputs and deliberately mismatched stories are regression
checks. They do not estimate live article quality. Once a blind case is used
to improve a rule, further runs on it count as regressions.

The previous approved capture window contains both a deterministic URL sample
and oversampled parser misses. Replay each distinct combination of original
HTML fingerprint, URL and language on the same bytes. Separately compare
the in-process Rust wheel and the pinned Python fork
`426c926753534c76cb5a681c6e7fec89212f79d3` on the URL sample only.
Alternate the two engines in warmed processes over three passes. Include
Article creation, set_html, parse and field access. Exclude downloads and
storage. Check title, body and date against each engine's own reference.
Peak resident memory is measured per worker, including the Python runtime.

## Decision

No publisher refetch, HTML capture or extra proxy activity was required.
There was no rerun of the historical 100K set. The promotion decision is
**HOLD** pending candidate-specific paired and independent source evidence.
Review wrong articles, lost material and harmful additions explicitly. Keep
all required languages pending until the minimum sample and quality targets
are met. Python remains primary and the paired expiry stays unchanged.
