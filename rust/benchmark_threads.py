"""Measure the installed Rust extension on shared, decoded local fixtures."""
import argparse
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import resource
import statistics
import sys
import time

import emalpha_newspaper

ROOT = Path(__file__).resolve().parents[1]


def extract(html):
    return emalpha_newspaper.parse_article(html, "https://example.org/article", "en")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--workers", type=int, default=1)
    parser.add_argument("--runs", type=int, default=5)
    args = parser.parse_args()
    if min(args.workers, args.runs) < 1:
        parser.error("workers and runs must be positive")
    paths = sorted((ROOT / "tests/data/html").glob("*.html"))
    if not paths:
        parser.error("No HTML fixtures")
    sys.path.insert(0, str(ROOT))
    from newspaper import Article
    pages = []
    for path in paths:
        article = Article("https://example.org/article", fetch_images=False, language="en")
        article.set_html(path.read_bytes())
        pages.append(article.html)
    expected = list(map(extract, pages))
    rates = []
    with ThreadPoolExecutor(max_workers=args.workers) as pool:
        for run in range(args.runs + 1):
            start = time.perf_counter()
            output = list(pool.map(extract, pages))
            elapsed = time.perf_counter() - start
            for path, actual, reference in zip(paths, output, expected, strict=True):
                if actual != reference:
                    raise ValueError(f"Output differs from serial extraction on {path.name}")
            del output
            if run:
                rates.append(len(pages) / elapsed)
    rss = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss
    mib = rss / (1048576 if sys.platform == "darwin" else 1024)
    print(f"{len(pages)} pages, {args.workers} threads, {args.runs} timed runs, "
          f"median {statistics.median(rates):.1f} pages/s, peak process RSS {mib:.1f} MiB")


if __name__ == "__main__":
    main()
