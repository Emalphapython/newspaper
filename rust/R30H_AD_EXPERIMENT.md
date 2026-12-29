# R30H generic ad label experiment

**Hold for review.** A generic ad label can hide the entire story. Ignoring it
also lets a promotion become the only result. That matters because a nonempty
body prevents the caller from retrying. Downstream relevance scoring cannot
recover the missing story.

R30H removes ad, ads and advertisement from the generic class and ID noise
pattern on R30G (9e239f4). Explicit slot attributes and unrelated rejection
rules remain. The narrower offline comparison allowed recovery with a matching
headline in an article and two substantive paragraphs. It is experimental and
is not part of this patch.

## Same-input replay, December 29, 2026

We verified the hashes of 3,339 captured HTML inputs and replayed 3,710
HTML, URL and language combinations using isolated builds. R30G reproduced
every recorded R30F body in this set. Count each changed URL once below.

| Effect relative to R30G | Generic rule off | Narrower recovery |
| --- | ---: | ---: |
| Empty to reporting, Greece and Thailand | 7 | 7 |
| Empty to reporting, Swiss editions of one market report | 3 | 0 |
| Extra advertising labels | 2 | 0 |
| Whitespace only | 4 | 0 |
| Lost a useful summary | 1 | 0 |
| Video page switched from short comment to unrelated streaming promotion | 1 | 0 |
| Total URLs changed | 18 | 7 |

All seven Greek and Thai recoveries matched Python exactly. The Swiss copies
contained the Visa reporting. The Portuguese travel story lost a summary
about daily costs in India and Vietnam, leaving the same body as Python.
The video page had no established reporting loss.

Four recoveries came from 893 randomly sampled URLs. Six came from 779
additional URLs sampled for parser misses. These results cannot estimate a
traffic-wide win rate. In a later batch of 423 paired attempts, 88 captured
HTML inputs covered 99 combinations and 55 URLs, including eight prior URLs.
Neither change affected any later output. This small check gives limited
evidence on other publishers.

## Controls

The pinned Python fork (426c926) retained standalone ad markers on 319 of
8,451 URLs with text on both sides, compared with 11 for R30F. The check used
the first successful pair per URL and multilingual marker lines. It does
not measure ad volume.

In synthetic layouts the page title describes a bridge. A report states the
budget and opening date. A competing promotion offers an investment account.

| Successful extraction or error across 15 layouts | Python | G | Rule off | Narrower |
| --- | ---: | ---: | ---: | ---: |
| Both facts kept inside labelled wrapper | 15 | 1 | 13 | 7 |
| Both facts kept around inline promotion | 15 | 15 | 15 | 15 |
| Promotion included alongside facts | 14 | 1 | 13 | 1 |
| Promotion alone accepted under conflicting headline | 15 | 1 | 13 | 1 |

These are stress cases, not production frequencies. In seven additional
layouts where the promotion repeated the page headline, narrower recovery
also accepted six. Matching titles alone give weak protection.

Run `cargo test --locked --test ad_label_retention` to check wrapper recovery,
fact ordering and independent exclusions. Run `cargo test --workspace --locked
--no-fail-fast` for the full comparison. No existing tests were changed.
The baseline and narrower build each passed all 1,144 pre-existing top-level
integration tests in the combined harness. Both failed two of the three new
controls. R30H passed the three new controls and failed 63 older tests.
Many enforce ad exclusion. Review standalone and competing stories separately
from tolerable extra lines before changing any expectations.

Of the 63 failures, 28 printed two string values. In 19 the expected nonempty
lines still appeared in the result, eight expected empty text, and one
returned a different body. These categories describe test assertions, not
the number of real articles harmed. The other 35 require separate review.
