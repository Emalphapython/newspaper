# Offline article recovery on 100,000 cached pages

**33 new bodies, zero previously extracted bodies changed, 1,643 pages still empty.**
The comparison verified all 100,000 input HTML and URL hashes. Titles,
resolved publication dates and detected and effective languages were identical
between the two Rust builds. Of the remaining blanks, 1,019 were empty in
both parsers and 624 had some Python text. That text may include noise.

| Run | Nonempty | Parse CPU seconds | Peak worker RSS | Wall seconds |
|---|---:|---:|---:|---:|
| Prior Rust parser | 98,324 | 346.56 | 48.52 MiB | 192.68 |
| Rust with recovery and empty-page discovery | 98,357 | 416.12 | 43.80 MiB | 222.95 |
| Archived Python reference | 92,601 | 6,016.69 | 259.09 MiB | Unavailable |

The Rust runs used three release workers with automatic language detection.
CPU time covers parsing, including discovery on empty results. Wall time
also includes reading, decompressing, hashing and recording results.
Peak memory is the highest single process reading, not total system memory.
The candidate processed 240 pages per CPU second and used 20.1% more
parse CPU in the full run. Compilation, tests and a separate discovery
audit overlapped parts of the replay. The earlier Python reference used the
same inputs but different worker lifetimes, Python Article construction
and additional metadata extraction. Its CPU time was 14.46 times the
candidate's. This is not a simultaneous Python benchmark.

### Paired CPU check

On 3,000 deterministically sampled pages, the prior build used 8.510 CPU
seconds and the candidate used 8.549 (+0.46%). One worker ran both builds
on each of 12 batches of 250, alternating which ran first. Batch differences
ranged from −8.4% to +9.5%. The 20.1% increase did not repeat here. The
smaller sample cannot rule out a regression on the full corpus. Run
`python3 paired.py` in the replay directory to repeat this check.

## What the new readers recovered

| Source | Added bodies | How the reader identifies a story |
|---|---:|---|
| Arc Fusion, Chosun | 22 | Failed article layout, matching canonical path, story ID and headline |
| Next.js, Saudi Press Agency | 7 | Requested route, query, news ID, title and public description |
| Next.js, Desde Entre Ríos | 3 | Requested slug, post, headline, publication metadata and lead |
| Nuxt, JAVAFX | 1 | Indexed response for the requested story, metadata, slug and headline |

All 33 were empty in the previous Rust build. The pinned Python reference
returned empty text on 32. On the [JAVAFX story](https://www.javafx.co.id/news/wall-street-rebound-saham-teknologi-dan-ai-menguat-jelang-keputusan-suku-bunga-the-fed),
Python returned 58 characters and the Nuxt reader recovered all three paragraphs
(1,398 characters). A [Chosun interview](https://www.chosun.com/english/market-money-en/2026/12/01/EA6B5TVZQBDO5OQOJPQSXDOXEI)
had an empty final block after 7,023 characters of reporting. The reader
now skips that block. The links identify the stories. Comparisons used
saved inputs, so subsequent changes to the websites do not affect the results.

The recovered copy was checked against the primary records embedded in each
page. One Spanish story dropped a trailing BBC credit, with attribution
retained in the body. Eight recoveries have no resolved publication date.
The Python extension produced the same 33 bodies as native Rust.

## What remains unresolved

A separate scan of all 100,000 pages found declared JSON alternatives on
14,543 pages across 3,759 hosts. Of those, 14,487 pointed to WordPress
posts. None of the 14,540 distinct target URLs matched a cached page URL.
The full discovery audit took 121.29 seconds wall time. Normal use checks
only empty results in the existing HTML tree.

Three empty pages advertised a JSON alternate. The saved HTML showed
a [headline and sharing controls](https://www.aip.ci/le-conseil-du-cafe-cacao-place-la-responsabilite-societale-au-coeur-de-son-action),
a [photo gallery](https://centralelectoral.ine.mx/2026/12/12/evaluacion-para-supervisores-y-capacitadores-electorales-rumbo-a-la-eleccion-2026-2027)
and a [title with sharing and related links](https://gazetadetoledo.com.br/chumbinho-avalia-a-manifestacao-realizada-em-frente-a-sede-da-copel-em-toledo-na-ultima-sexta-feira-27).
None earned a recovery. Two other candidates were suppressed after review
found a subscriber prompt and a hidden draft.

The Uzbekistan Parliament case explains why discovery and response parsing
are separate. A saved HTML shell contained neither the report nor a declared
article link. A separately saved public response yielded 12,920 characters
and the original time zone. This separate check is excluded from the 100,000.
A script-only endpoint, an arbitrary JavaScript computation or a missing
response remains outside this offline path. No QuickJS engine was added.

## Verification

The final run passed 923 library tests, eight renderer tests and 34 Python
tests. Formatting, Clippy with and without Python, release compilation and
saved-input binding checks passed. No browser, paid proxy, live article
request or deployment was used in this run.

From `rust/`, run `cargo test --workspace --locked`. With the extension
built and on PYTHONPATH, run `python -m unittest test_offline_state`.
The private replay files live under `.local-benchmarks/r29/` in the
benchmark checkout. Saved HTML, body text and URL lists stay out of the
source distribution. From that directory, use `python3 verify.py result`,
`python3 verify_links.py result` and `python3 check_delta.py` to check
the recorded outputs. The original and candidate snapshots are `base/`
and `result/`. The release harness uses macOS process timing and RSS.

The sample includes non-articles, inaccessible pages and repeated coverage.
Development used this cache. The added stories are a reviewed subset, not
a new random sample of the full corpus. Counting nonempty bodies cannot
establish 95% reporting retention, editorial accuracy or production throughput.

## Production shadow cutover

[Scraper PR 322](https://github.com/Emalphapython/news_scraper_python/pull/322)
merged as `00b471f28aa2d24f9199bd1c4ae0c36f85aa1c1e`.
The [dedicated rollout](https://github.com/Emalphapython/news_scraper_python/actions/runs/50745653754)
ran on 2026-12-21 from 06:47:23 to 06:47:29 UTC. The R29 pod became
ready at 06:47:28 UTC. Use **06:47:29 UTC (12:32:29 Nepal time)** as the
release boundary and require `rust.engine == "r29"` when attributing
results. A batch captured at 06:47:54 UTC had no engine marker. A timestamp
alone cannot identify which worker produced the comparison.

The rollout went directly from R27C to R29. Python continues to own the
production output. The R29 worker stores the comparison and a Boolean
`has_api_candidate` in the existing shadow prefix. No new requests or
JavaScript execution are enabled. Collection expires on 2026-12-29 at
00:00 UTC. The original R28 dispatch was conditional on the old branch SHA.

- Image tag `shadow-1bd7c09-r29-20261221`
- Runtime and ECR digest `sha256:193c6bebd928500db85912d971a2084a1bb80735a4fd93e37453212021655dc0`
- Linux binary SHA256 `14b5db1a9d87bdd661ce4dbc25db3a80786f3c42e1860698d755d5c04eddc7d1`
- One of one replicas ready, zero restarts, newest ECR image verified and no obvious recent log errors at initial check.

## R29A · React stylesheet completion

[Scraper PR 323](https://github.com/Emalphapython/news_scraper_python/pull/323)
pins the standalone parser and keeps a reproducible R29 source delta in
`shadow/r29a.patch`. Only the core parser and the engine label changed
in the shadow executable. The optional renderer is absent.

On a later static copy of the [Polish Radio report](https://polskieradio24.pl/sport/warta-zawiercie-znow-musiala-uznac-wyzszosc-perugii-polacy-ze-srebrem-kms-siatkarzy),
R29 returned no text. The original production capture had a different
digest. Both Python extractions were identical. R29A recovered 1,286
characters from that later HTML, including the result, the 18–18 tie and
prior tournament history. The headline and timestamp were preserved.
The page used a dynamic CSS descriptor inside a React $RR call. The
unsupported descriptor prevented two nested $RS insertions from being
recognized. Matching the descriptor does not fetch the asset or authorize
unrelated hidden text. No input from the older 100K benchmark matched
this new pattern in a scan of decompressed HTML.

Reproduce with `cargo test --locked --test stream_assets dynamic_stylesheet`
in the Rust crate. The regression test failed before the change. All
924 Rust tests and eight scraper shadow tests passed after it.

[Dedicated production workflow](https://github.com/Emalphapython/news_scraper_python/actions/runs/50758929044)
ran the rollout step from 08:20:09 to 08:20:52 UTC on December 21, 2026.
Filter on `rust.engine == "r29a"` because retiring R29 pods can still
complete in-flight work. The first R29A archive observed at 08:21:57 UTC
had seven nonempty results and matched the source SHA256.

- Production merge `3b95997367b9ae30d8dce10fa6499c88ed712964`
- ECR tag `shadow-1bd7c09-r29a-20261221`
- Runtime digest `sha256:11fa98ff0147fab0e7b083e9427860bd6c2bbbabac424108cfdd7925f8fe9fb5`
- Linux binary SHA256 `b5f7be6e2efc245f8d9ac2589fa760c8e34eaf75f597ca0cfa97c5cd3d71dbfb`

## December 21 • Numeric article routes, local only

On the [fuel price report](https://radiokierowcow.pl/artykul/3765715),
the heading advertised the radio app. Python saved 166 characters of
promotion. The archived Rust result was empty and R29A also returned
nothing on the same saved HTML. The local extension recovered the title,
lead once and all reporting paragraphs, including PLN 5.88, 6.51 and 6.85.
It returned 2,545 characters, excluding the PAP/ans credit. The publication
date remained unset.

When the normal body is empty, corroborate the Next.js primary record
against the numeric route, request, headline and lead before accepting
its public HTML. A matching ID alone is insufficient. No script execution
or extra fetch is needed. Reproduce offline from rust/ with
`cargo test --locked --test application_state numeric_article`.
The positive fixture failed before the fix. All 926 workspace tests
passed afterwards. None of the 1,643 cached R29 empty inputs contained
this route marker. This check gives no estimate of general recovery rate.
