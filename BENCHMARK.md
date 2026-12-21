# Newspaper3k and EM Alpha Newspaper on 100,000 saved pages

R27C, the Rust candidate, returned text on 98,324 pages. The [Python reference](https://github.com/Emalphapython/newspaper/commit/426c926753534c76cb5a681c6e7fec89212f79d3) returned text on 92,601. A separate review found that Rust preserved the reporting in **1,011 of 1,049 eligible stories (96.38%)**. The review covers a sample. A nonempty result can still contain the wrong story.

## Offline replay

Both parsers received the same saved HTML and URLs with automatic language selection and one attempt per page. The Rust replay verified all 100,000 IDs and HTML hashes. Its three workers finished in 187.335 seconds including startup, local reads, decompression and results collection. The Python batches ran separately.

| Measure | Python | Rust |
|---|---:|---:|
| Pages with text | 92,601 | 98,324 |
| CPU seconds | 6,016.69 | 380.27 |
| Pages per CPU second | 16.62 | 262.97 |
| Median time per page | 47.97 ms | 3.15 ms |
| 95th percentile | 162.65 ms | 9.73 ms |
| Highest individual worker RSS | 259.09 MiB | 115.91 MiB |

Both returned text on 91,976 pages. Only Rust returned text on 6,348, only Python on 625, and neither on 1,051. An empty body can trigger a retry. Relative to nonempty Python results, 951 titles, 337 timestamps and 33 language values differed.

Rust processed 15.82 times as many pages per CPU second. Peak memory for the largest worker fell by 55.26%. Total system memory and live network throughput remain unmeasured.

For a separate timing check, single processes alternated batches of 300 over 1,200 identical inputs with retries enabled. Python retried 79 inputs and Rust retried 24. Parsing took 67.606 seconds in Python and 3.906 in Rust. Including local reads, the times were 69.757 and 5.268 seconds. The offline benchmark used a macOS ARM64 Python 3.11 wheel. Other platforms and a separate shadow subprocess can have different costs.

## What the review measured

Two disjoint randomized samples of 600 pages each excluded earlier reviews and duplicate URLs and HTML hashes. Reviewers saw randomized, unlabeled outputs. A separate review screened Python results for eligible reporting. The second sample checked stability after the first estimate. The final candidate matched all 1,200 reviewed outputs from the preceding build, including metadata.

| Review standard | First | Second | Combined |
|---|---:|---:|---:|
| Reporting preserved | 508/527 | 503/522 | 96.38% |
| Reporting plus exact title, timestamp and language | 497/527 | 491/522 | 94.18% |
| Reporting before excluding unusable Python results | 523/545 | 520/550 | 95.25% |

Formatting differences and one or two omitted sentences were acceptable when the meaning survived. One missing material fact counted as a miss. Examples among the 38 misses included omitted match statistics and distribution terms extracted in place of a bond story. Ads, pop-ups, footers and unrelated recommendations should be judged separately from missing facts.

The approximate 95% Wilson interval for reporting retention is 95.07% to 97.35% assuming independent articles. Publisher clustering, accessibility, language mix and judgment about source credits limit generalization. The private corpus and article contents are excluded. A live comparison should reuse each fetched page and check both lost reporting and unwanted extra text.
