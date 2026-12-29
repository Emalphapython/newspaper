# R30X · Preserve the date and the price qualification

Python continues to handle production requests, retries and publication.
The Rust shadow uses paired inputs. Raw HTML capture stays off. The
comparator is R30W at `8f582dfc47fea8d9a963564aead3db4b9ab25ccc`.

## What a reader sees

| Saved example | R30W characters | R30X characters | Change |
| --- | ---: | ---: | --- |
| Cuba timeline, two captures of one report | 75,575 | 75,922 | Each of the 24 entries keeps its date. The July 2015 reopening of embassies is back in the chronology. |
| Insurance comparison | 5,012 | 5,117 | A note below a table names the eligible fuel retailers and separates the 50% and 15% reward limits. |

A date in a narrow column was scored as a short block on its own. A
short event could disappear for the same reason. The parser now checks
for an ordered sequence of date and event pairs in prose it already
selected. It can restore a single short interior event under a selected
heading. It never uses those dates to set the publication timestamp.

A numeric footnote in a table note could cause the parser to reject a
short paragraph as a linked caption. It could also turn the year at the
end of a longer sentence into a decimal. For example, in a test a citation
numbered 8 changed “2031.” to “2031.8”. R30X excludes a terminal citation
from scoring and from the number after checking the surrounding table
and its ownership. It keeps the explanation in place.

Both changes use document structure and text. Neither requires a
publisher name, URL fragment specific to a publisher, or a new fetch.

## What changed across saved inputs

| Input set | Inputs | URLs | HTML digests | Changed | Unchanged |
| --- | ---: | ---: | ---: | ---: | ---: |
| Earlier production sample including targeted misses | 4,047 | 1,886 | 3,635 | 3 | 4,044 |
| Separate saved diagnostic inputs | 544 | 379 | 532 | 0 | 544 |

All three changed bodies retained their earlier paragraphs in order.
A separate HTML reader verified all 49 revised passages in order after
excluding hidden elements and common non-story regions. This check
includes 24 timeline entries twice. It cannot reproduce computed styles.
There was no change to titles, publication dates, language, rendering
decisions or API discovery flags. No output changed from empty to
nonempty or the reverse.

Three independent AI reviewers saw only the paired outputs with the
engine names masked. One favored the new timeline. Two rated the
accounts equivalent because much of the chronology survived elsewhere.
All three judged both insurance extracts usable. They noted that R30W
already gave the overall cap and covered the main conditions. These are
improvements in precision. Counting three new articles would inflate
the result.

## Verification

Run from `rust/` with the lock file in place.

```sh
cargo test --locked --test dated_rows --test table_notes --test editorial_notes --test inline_evidence --test section_context --test schedule_rows
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --release --locked
cargo check --locked --features python
```

Five timeline cases and four table tests failed against the previous
release library. All 33 focused tests passed after the change. The two
new CLI examples failed independently against the earlier executable and
passed on R30X. The workspace passed 1,506 tests with no failures or
ignored tests. The packaged wheel passed import, Python rollback and 30
compatibility checks.

The previous 6,252 synthetic layout probes retained the same outcome
counts. The 195 cases outside success and expected empty categories
persist, including the 48 variants of one wrong-edition case. The
250 opening and FAQ checks passed. These are stress tests on related
templates, separate from the measured production sample.

A separate differential check passed 228 generated probes covering
calendar boundaries, hidden or disputed rows and numeric citations
after short and long sentences.

## Separate blind comparison with Python

For R30W we checked a 1,035-URL sample of earlier production inputs.
It is the sample used for timing, with output digests matched to both
parsers. R30X changes two of those URL results. The following judgments
describe R30W. There is no claim that the review is an independent
release holdout.

The bodies were identical on 270 URLs, equivalent after normalizing
Unicode and whitespace on 18, and both empty on 31. Reviewers saw the
other 716 pairs with the parser names hidden and the sides shuffled.
One AI review covered each pair. Two more independently checked all
15 apparent Python advantages, the one ambiguous pair, and 35 controls.
All three agreed on 49 of these 51. Majority review changed one win
on each side to a tie.

| Among the 716 differing pairs | Count |
| --- | ---: |
| Comparable usable reports | 454 |
| Rust retained more reporting or better identified the story | 175 |
| Python retained more reporting or better identified the story | 14 |
| Neither usable | 72 |
| Different sections with no clear winner | 1 |

All 14 Python advantages had a restriction, paywall or visibility
signal somewhere on the page. This observation does not tell us which
individual facts were publicly available. Count those as Python
advantages pending a check of each passage. The two additional
reviewers on the Arabic market report judged both versions usable
because both gave the closing price. Its missing historical prices
and dates remain worth recovering.

These are judgments on outputs, with asymmetric additional review.
Identical text can be wrong in both engines. The scores establish
neither a population win rate nor performance in each language.

## Parsing cost

Both workers used the Python Article API with the same 1,035 sampled URLs,
1,033 exact HTML digests, language settings and three passes in alternating
blocks on macOS ARM64. The sample is drawn by URL hash, excluding the
additional targeted misses. Times cover article construction, set_html,
parse and reading the fields. Downloads and storage are excluded. The
Python fork was pinned at `426c926753534c76cb5a681c6e7fec89212f79d3`.
Every execution matched its own reference for title, text and date.

| Median across passes, except memory | Python fork | R30X wheel |
| --- | ---: | ---: |
| Parses per second | 17.85 | 288.47 |
| CPU time per input | 56.02 ms | 3.47 ms |
| 95th percentile latency | 152.89 ms | 8.82 ms |
| Peak resident memory over all passes | 278.3 MiB | 110.3 MiB |

The ratio of median throughputs was **16.17×**. Across all executions
the pooled speedup was 15.70×. CPU time per input fell 93.8% and peak
worker memory fell 60.4%. At warmup the Rust worker used more memory
(56.9 MiB versus 47.7 MiB). These figures measure local parsing through
the Python binding. The paired production shadow runs an additional CLI.

On the first pass 921 URLs returned text in both, 69 only in R30X, 14
only in Python and 31 in neither. These counts describe coverage only.

## Limits and rollout

The current chronology check requires 4–64 rows, a unique ordered run
inside a single article, and at least two labels more specific than
a year. It accepts selected calendar forms including ISO and Japanese
day labels. Reversed order and some localized month names can still
lose dates. The citation logic covers terminal numeric references in
an adjacent figure table. It does not generalize to every footnote.

A separate review flagged an Arabic market story missing a performance
table, an unresolved wrong-story video description and inconsistent
handling of preview and restricted text. None of these is fixed here.
The original four R30R pages have no saved HTML.

Keep Python primary. The paired trial still ends on December 31 at
05:45 Nepal time. The live label for this release is `r30x`.
Verify the pinned deployment and actual paired results separately.
A rollback must check that the candidate is still current before
restoring the R30W image. No collection window has been extended.
