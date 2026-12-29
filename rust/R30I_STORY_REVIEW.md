# R30I · Retaining the story inside a page layout

**Experimental. Keep Python as the production decision maker.** This is an
offline candidate above [R30H](R30H_AD_EXPERIMENT.md). R30F is the deployed
shadow. The caller at `7bc47b8` pins Newspaper3k `426c926` and normally
stops retrying as soon as the body contains text. A lone promotion can
therefore cost a later chance to recover the story.

## What changed

Keep generic ad words in CSS classes and IDs out of the generic exclusion
rule. Remove obsolete exceptions for those words. Check explicit placements,
independent panels and access restrictions separately. A hidden or restricted
story cannot borrow a layout exception.

Corroborate the story with headings, the publisher's metadata and the
structure of the containing page. Recover visible decks, explicitly named
public parts and a verified primary column in a component's default slot.
A color class containing `premium` can describe a badge on a public page.
The completed stream must have a matching free article declaration before
that exception applies. The parser runs offline without executing scripts.

## Frozen development replay on December 29, 2026

The replay verified 3,581 original HTML hashes across 3,992 distinct
HTML, URL and input-language combinations. It includes repeated stages and
syndication. Count the first sampled attempt once per URL below. The first
row is the deterministic 10% URL sample. The second selects additional
misses and is unsuitable for estimating traffic-wide rates.

| URLs returning text | URLs | Python | F deployed | G baseline | H labels off | I candidate |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Stable sample | 993 | 893 | 945 | 945 | 950 | 950 |
| Additional misses | 845 | 147 | 482 | 482 | 497 | 507 |

Across the 1,838 URLs, H recovered text on 20 formerly empty URLs. I added
10 more. No nonempty F body went blank. Applying the caller's length limits,
all titles and dates matched F. The 30 new bodies included 23 substantial
outputs, six short previews and one Hebrew live update with unresolved story
identity. Several Swiss editions shared material. These are development
observations and include repeats of the same news.

A separate control reinserted only the three generic words into the final
I build. That one-line reversal blanked 23 URLs compared with I. These
include the 20 recovered by H plus two Japanese stories and a Polish story
once covered by old layout exceptions. The other eight differences were
nonempty edits. Reverting to a known revision and toggling the expression
after simplifying the exceptions are different operations.

I also restored a lost travel summary, kept an unrelated streaming offer
from displacing a short comment, and removed a sponsored buy/sell pitch from
a German equity report. Eight F bodies changed while remaining nonempty.
Four changes were whitespace, three added ad markers and one added a
financial summary. No downstream model scores were measured.

## What could still go wrong

- A page with the right headline and unrelated promotional copy can fool
  the parser. In 15 constructed layouts, G retained both facts on one
  labelled story, H and I on 13, and Python on all 15. The respective
  standalone promotion acceptance counts were also 1, 13, 13 and 15.
  These are stress tests. They do not estimate production frequencies.
- The 993-URL replay had 12 Python-only outputs. Seven were unrelated or
  boilerplate. Five contained facts on subscription-marked pages. The public
  preview boundary remains unresolved. There were also 17 large shortfalls
  among nonempty pairs. A short lead can hide a real omission, while Python
  sometimes duplicates the story or selects another article.
- In the same sample, I would have stopped before a later Python result on
  38 observed retry sequences, as would F. No new early stop appeared
  relative to F. A missing subsequent attempt cannot be simulated reliably.
- In a Turkish report and a Canadian one, the heading belonged to one
  article element and the rest of the report to a second element. The
  selector chose the heading's owner. Keep this failure separate from ad
  filtering. A fix needs controls for unrelated recommendations and feeds.
- Against the unchanged H integration tests, I passed 1,091 and failed 56.
  Within the 63 earlier failing tests, 628 input calls produced 167 changes
  from G. Of those, 77 kept the original lines and added text, 77 went from
  blank to text, 12 replaced other text and one lost only an update notice.
  Tests in I compare neutral and labelled layouts and separately exercise
  explicit placement and visibility controls. The revised suite passing
  does not erase the policy tradeoff above.

## Independent check after the code freeze

The last 510 paired attempts contributed 47 URL-hash sample attempts.
We removed three retries, seven prior URLs and four repeated Python bodies.
One editor saw the original sources and selected essential facts before
the other two received randomized, anonymous A/B packets. They excluded
a live market listing and a quote tab with no filing. In four cases a
third blind reading resolved differences over exact quotations or noise.
Both readers agreed on identity and fact presence in all 62 outputs.
These were independent model reviews using the same model family. Product
sign-off is still pending.

| Pages with every selected fact | Reviewed pages | Python | I |
| --- | ---: | ---: | ---: |
| English | 19 | 19 | 18 |
| French | 6 | 4 | 5 |
| Italian | 5 | 4 | 5 |
| German | 1 | 1 | 1 |
| Total | 31 | 28 | 29 |

The reviewed pages include two profiles. Removing them gives 26 of 29
for Python and 27 of 29 for I. Each engine selected the target on 30 of
31 pages and captured 73 of 78 facts. I retained the facts that Python
had on 29 of 30 usable Python reports. Both missed a French report and
returned promotional material. The public preview reported a price change.

**Hold R30I.** The one loss relative to Python was a business retrospective.
F, G and H returned 13,157 characters. I kept only the 211-character lead
and lost all three selected facts, including the regional output estimate.
The publisher explicitly marked the section as premium and the article as
unavailable for free. Treat this as a separate access-boundary decision
and retain the loss in the comparison.

In the blind set, G to H changed one body by adding a newsletter prompt.
The gains over Python were already present in F. On three additional
diagnostic URLs, H recovered text identical to Python. Across the full
capture, the first attempt per URL gave 1,035 stable sample URLs and 851
additional misses. Switching off the three generic words added 5 and 18
nonempty results in those groups, respectively. Other changes in I added
11 more in the second group. The totals describe text coverage only.

Every measured language remains below 20 eligible examples in this review.
The comparison used archived inputs and an offline candidate. It supplies
no production pairs attributable to R30I.

## Timing and checks

On macOS arm64, two isolated Python processes alternated on matched blocks
of 12 pages. Each ran three passes over the 993 URLs. Timing covered article
construction, `set_html`, parsing and reading title, body and date. Downloads
and serialization were outside the timer. Across all passes, Python took
180.38 seconds and the bundled Rust parser took 10.94 seconds, a **16.49×**
speedup. Process CPU time was 174.88 versus 10.70 seconds. Peak process
RSS was 241.38 versus 79.48 MiB. Each engine repeated its own outputs on all
three passes. Results apply to this workload and host.

Timing the native parsing function separately, four balanced passes gave
3.31 ms CPU per input for F and 3.35 for I, a 1.2% increase. G to H alone
changed CPU by 0.25%. The comparison includes no fetches or model calls.

Run the following from `rust/`. To audit behavior under the old contract,
compile the untouched H integration tests against the I library in a
separate worktree. Keep the original test files intact for that run.

```sh
cargo test --locked --test placement_context --test menus --test public_parts
cargo test --locked --test stream_assets --test multipart_prose
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked --no-fail-fast
cargo build --workspace --release --locked
```

No primary rollout follows from these results. The
[multilingual promotion check](README.md#multilingual-promotion-check)
requires independent, release-specific production evidence.
