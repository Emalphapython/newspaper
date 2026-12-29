# R30Z · Preserve the story across layout wrappers

The production scraper keeps Python in charge of output and retries. Rust
reads the same HTML in the paired shadow. This revision adds no downloads,
browser, proxy calls, publisher overrides or raw capture. The baseline is
R30Y at `bdaf2e7b917dd5882d04c0cc0000882dd2f6dec8`.

## What changed

- A layout class can describe a page with a sidebar or a styled panel.
  Check the visible opening, headline, supporting descriptions and article
  ownership before excluding the paragraph. Keep a repeated lead once.
  A corrected price or percentage takes precedence over a stale summary.
- A postback form can wrap an entire article. If normal extraction finds
  nothing, check the controls, heading, article column and visible text.
  Keep all consecutive paragraphs in the confirmed column, including the
  final short price. The column check uses a 1,280 px desktop width for
  simple maximum-width conditions. A small positive text indent is normal.
- If the site appends its own name to a multi-part headline, verify the
  complete title, publishing organization, article record and page address.
  Read the separate published record only after normal extraction fails.
  Hidden page copy supplies no body text.
- A standalone series in a document fragment needs a complete observation
  date on each row. Two decimal prices on a sales grid cannot supply a date.

## Same-input replay

| Evidence | Inputs | Changed | Shorter bodies |
| --- | ---: | ---: | ---: |
| Existing paired sample and targeted misses | 4,047 | 4 | 0 |
| Separate diagnostic replays | 544 | 0 | 0 |

The first set contains 1,886 distinct URLs and 3,635 HTML hashes. Four
empty bodies gained reporting. The corresponding extraction hints changed
to content. No other measured fields changed. All four came from the
targeted set, outside the 1,035-URL timing sample.

| Reporting | Python chars | R30Y | R30Z | Evidence |
| --- | ---: | ---: | ---: | --- |
| Hebrew, US policy | 4,147 | 0 | 4,002 | Matched the full headline to a separately published record. |
| Arabic, exchange rates | 759 | 0 | 745 | All twelve quotes survived, including the final selling rate of 140.2. |
| Chinese, exhibition | 137 | 0 | 137 | The desktop photo report matches Python exactly. |
| Hebrew, parliamentary exchange | 887 | 0 | 969 | The debate and unity vote survived with some unrelated headlines. |

Three independent reviewers received shuffled pairs consisting of a URL,
two titles and two bodies, with parser names removed. All three judged
the four final reports comparable to the pinned Python output. The Arabic
headline and body disagree about the weekday in both versions. The first
draft lost the final selling rate. We checked all 12 quotes in the final
pair, and the Chinese body matched character for character. The Hebrew
records can include related headlines or drop media credits. The reviewers
compared outputs on development cases. These are diagnostic judgments,
unsuitable for certifying the unseen population.

## Matched performance

Both workers used the Python Article API with the same 1,035 sampled URLs,
1,033 exact HTML digests, language settings and three passes in alternating
blocks on macOS ARM64. The sample is drawn by URL hash, excluding the
additional targeted misses. Times cover article construction, set_html,
parse and reading the fields. Downloads and storage are excluded. The
Python fork was pinned at `426c926753534c76cb5a681c6e7fec89212f79d3`.
Every execution matched its own reference for title, text and date.

| Median across passes, except memory | Python fork | R30Z wheel |
| --- | ---: | ---: |
| Parses per second | 17.91 | 292.69 |
| CPU time per input | 55.77 ms | 3.42 ms |
| 95th percentile latency | 150.40 ms | 8.66 ms |
| Peak resident memory over all passes | 305.7 MiB | 127.9 MiB |

The ratio of median throughputs was **16.34×**. Across all executions
the pooled speedup was 15.77×. CPU time per input fell 93.9% and peak
worker memory fell 58.2%. At warmup the Rust worker used more memory
(57.0 MiB versus 47.7 MiB). These figures measure local parsing through
the Python binding. The paired production shadow runs an additional CLI.

On the first pass 925 URLs returned text in both, 69 only in R30Z, 10
only in Python and 31 in neither. These counts describe coverage only.

## Checks

Run from `rust/` using the checked-in lock file.

```sh
cargo test --locked --test form_story --test branded_record --test story_identity --test adjacent_summary --test closing_tables --test cased_layout --test edition_identity --test layout_safeguards --test ld_identity --test postback_regions
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --release --locked
cargo check --locked --features python
```

The ten focused targets passed 116 tests. The workspace passed 1,558
tests with zero failures and none ignored. The wheel passed 30 API
checks, import and rollback on saved HTML. All four new CLI examples
reproduced missing information on the previous release and passed on
the final executable built for the host.

The draft accepted a privacy notice and a record with disputed identity,
lost a complete embedded component to a shorter metadata excerpt, and
could repeat a superseded rate. New negative tests exercise these cases.
Coverage also includes offscreen paragraphs, conditional desktop rules,
a conflicting edition, and a date-shaped sales grid.

Additional offline comparisons are diagnostic. A panel test with 250
inputs had one changed expectation. A paragraph labelled recommended
contained the actual £27,500 eligibility limit, confirmed by both
descriptions. We kept that fact and the original reporting. All 249
other expectations held. In a separate 6,252-case layout stress set
against the earlier R30V baseline, 4,796 retained the intended report,
855 gained it and 60 stopped returning stale copy so a retry remained
available. There were 416 correctly empty results and 125 other outcomes.
Those 125 included 66 unchanged empty results, 48 unchanged wrong-edition
selections and 11 changes from the wrong edition to empty. These constructed
variants overlap and provide no estimate of incidence in production.

## Limits and rollout

Some ambiguous layouts remain unresolved. An unmarked unrelated
paragraph can follow a real story. Two editions may share exactly the
same headline. The reading-column check does not evaluate arbitrary
stylesheets. A synthetic record suite admitted 29 of 32 positive
controls and rejected all 185 disputed cases. An interleaved public
summary can still be too short to recover the full story.

The four original R30R incidents lacked archived HTML. We cannot claim
those exact pages are fixed. The later R30Y shadow also showed lost or
split reporting on coastal erosion, a share ranking, livestock guidance,
tax policy and wheat production. The original inputs for those five
stories were unavailable. Check future paired attempts independently.

Keep Python primary. The 29-language promotion check still lacks
sufficient independent evidence. Track the new engine as `r30z`.
The trial still ends December 31 at 05:45 Nepal time. Raw sampling
remains disabled. Verify the active digest before reverting to R30Y.
