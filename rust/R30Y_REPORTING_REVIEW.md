# R30Y · Keep public summaries and financial data

Python handles production output and retries. Rust receives the same
download in the shadow. This change needs no extra fetch, rendering,
proxy call or raw capture. The comparator is R30X at
`8bcce539a22bfec83455beabc0847d2b74b6b994`.

## What changed

A paragraph could win the prose score while its table disappeared. Keep
a complete adjacent series only when the subject and a signed amount
agree with the selected report. Preserve captions, row labels, dates and
units. A separate follow-up series needs its own visible introduction.
A bad second table cannot erase a verified first table.

A public subheading can lose to a sign-in prompt. A plain visible line
can now survive when the page, headline and article declaration agree
and the line adds information. Metadata corroborates the actual words
in the heading. It never supplies body text on this path. A closed region,
a conflicting owner or an incomplete insertion cannot supply a preview.
Generic class labels such as desktop or ad-copy alone cannot disqualify
a corroborated heading. The rules use no publisher or URL exceptions.

## Saved inputs

We compared each result against R30X, including title, text, publication
date, language, metadata language, rendering hint and link presence.

| Evidence | Inputs | Changed | Shorter bodies |
| --- | ---: | ---: | ---: |
| Previous shadow sample and targeted misses | 4,047 | 6 | 0 |
| Additional diagnostics | 544 | 0 | 0 |

The six bodies below gained reporting. Five changed the rendering hint
from blocked to content because public text was present. No other
compared fields changed. The first set contains 1,886 distinct URLs
and 3,635 input hashes. It includes cases used during development.

| Report | R30X chars | R30Y chars | What readers gain |
| --- | ---: | ---: | --- |
| Arabic, ADNOC Gas | 298 | 783 | Nine measures including a 3.11 annual low and 2.71 all-time low, each with its date |
| Chinese, municipal debt | 0 | 39 | Yields near a 20-year high |
| Chinese, chip legislation | 0 | 51 | The decision to neither sign nor veto and a warning about Taiwan |
| Japanese, Cuba | 0 | 46 | Activists' account that the crackdown began within hours of the attack |
| French, electronic invoicing | 0 | 272 | Timing, organizer and tax authority at a meeting for hosts |
| Chinese, gold | 0 | 54 | Gold fell on over 70% of the S&P 500's down days since September |

Three reviewers saw randomized pairs without version labels. All three
preferred R30Y to R30X on all six. The gold item was outside the five
targeted cases. These judgments establish that the additions are useful.
They do not establish the accuracy of other pages.

### Separate blind comparison with Python

Three other reviewers judged the same inputs against archived Python
text. Each row had one paired attempt in the available records.

| Report | Result | Why |
| --- | --- | --- |
| ADNOC Gas | Two ties, one Rust | Both retained the record close. Rust added valuations. |
| Municipal debt | Three Python | Only Python explained higher Treasury yields, heavy issuance and market volatility. |
| Chip legislation | Three mixed | Python described unanimous passage. Rust preserved the Taiwan warning. |
| Cuba | Two Rust, one mixed | Rust described the reported crackdown. Python named a dissident and gave context. |
| Invoicing | Three mixed | Python explained the difficulties of bookings through multiple channels. Rust identified the meeting. |
| Gold | Three ties | Both reported the co-decline rate and the annual outlook. |

Reviewers saw the URL, titles and outputs. This comparison does not
certify full-story retention, source identity or a language for promotion.

## Matched performance

Both workers used the Python Article API with the same 1,035 sampled URLs,
1,033 exact HTML digests, language settings and three passes in alternating
blocks on macOS ARM64. The sample is drawn by URL hash, excluding the
additional targeted misses. Times cover article construction, set_html,
parse and reading the fields. Downloads and storage are excluded. The
Python fork was pinned at `426c926753534c76cb5a681c6e7fec89212f79d3`.
Every execution matched its own reference for title, text and date.

| Median across passes, except memory | Python fork | R30Y wheel |
| --- | ---: | ---: |
| Parses per second | 17.83 | 288.05 |
| CPU time per input | 56.08 ms | 3.47 ms |
| 95th percentile latency | 151.68 ms | 8.74 ms |
| Peak resident memory over all passes | 270.8 MiB | 113.1 MiB |

The ratio of median throughputs was **16.16×**. Across all executions
the pooled speedup was 15.69×. CPU time per input fell 93.8% and peak
worker memory fell 58.3%. At warmup the Rust worker used more memory
(56.9 MiB versus 47.7 MiB). These figures measure local parsing through
the Python binding. The paired production shadow runs an additional CLI.

On the first pass 925 URLs returned text in both, 69 only in R30Y, 10
only in Python and 31 in neither. These counts describe coverage only.

## Checks

Run from `rust/` with the lock file in place.

```sh
cargo test --locked --test header_deck --test closing_tables --test dated_rows --test table_notes --test public_previews
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --release --locked
cargo check --locked --features python
```

The initial regression suite failed in six tests against R30X. Two new
CLI cases failed separately. The final candidate passes all 50 focused
tests, including 25 new ones, and both CLI cases. The workspace passed
1,531 tests with no failures or ignored tests. The packaged wheel passed
import, rollback and all 30 compatibility checks.

An early version applied stricter stylesheet checks to established body
selection. A replay exposed a cut from 3,284 to 973 characters on an
Australian tax story. A Peruvian holiday list also lost four dates. The
new checks now apply only to the new paths. The final comparison
restored both earlier outputs exactly.

The adversarial set includes mixed CSS selectors, stale stream fallbacks,
conflicting story declarations, linked company names with similar endings,
separated signs, percentages and missing table labels. The older 228
calendar, qualification and exclusion checks and the 250 opening and FAQ
checks passed. The previous 6,252 layout variants retained the same
counts, including 48 wrong-edition variants. These are synthetic probes.

## Limits and rollout

These are public subheadings. They cannot establish that the full report
or every material fact was retained. The caller can stop retrying on a
short nonempty body. None of the four matched preview cases in the
1,035-URL set has another paired attempt in the archived sample to tell
us whether a retry would have done better. The fifth preview comes from
the larger diagnostic set. No additional requests or storage were enabled.

This is a static approximation. It cannot resolve external stylesheets,
every nested CSS construct or an incomplete application stream. The
headings must be plain text, and the table path checks for a structured
series of decimal measurements near a selected paragraph. A synthetic
menu wrapper can still hide a valid table. Separate title-only and
promotional false positives in the ordinary scorer remain. The original
four R30R incidents have no raw input for an exact before/after comparison.

Keep Python primary. Independent retention evidence remains incomplete.
The paired trial ends December 31 at 05:45 Nepal time. The live label is
`r30y`. Confirm the running digest before restoring the previous R30X
image if rollback is needed. No collection window has been extended.
