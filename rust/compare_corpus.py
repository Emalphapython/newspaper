"""Compare the public Article APIs offline on indexed gzip-compressed UTF-8 HTML."""
import argparse
from collections import Counter
import csv
import gzip
import hashlib
import multiprocessing
import os
from pathlib import Path
import re
import resource
import socket
import sys
import time


def no_network(*args, **kwargs):
    raise RuntimeError("Network disabled in corpus comparison")


def initialize(engine, package):
    global Article, engine_name
    socket.socket.connect = no_network
    socket.getaddrinfo = no_network
    sys.path.insert(0, str(package.resolve()))
    import newspaper
    if Path(newspaper.__file__).resolve().parent.parent != package.resolve():
        raise ImportError("Unexpected newspaper package")
    Article = newspaper.Article
    engine_name = engine


def digest(value):
    return hashlib.sha256(value.encode()).hexdigest()


def preflight_rust(package, engine="rust"):
    # Check in the parent before writing output. A failed Pool initializer
    # can otherwise cause repeated worker restarts.
    initialize(engine, package)
    from unittest.mock import patch
    if engine == "bundled":
        from newspaper import emalpha_newspaper
    else:
        import emalpha_newspaper

    kwargs = {} if engine == "bundled" else {"parser_engine": "rust"}
    article = Article("https://example.org/story", fetch_images=False, **kwargs)
    if getattr(article.config, "parser_engine", None) != "rust":
        raise RuntimeError("Article did not select the Rust engine")
    extract = getattr(emalpha_newspaper, "parse_article_with_metadata", None)
    if not callable(extract):
        raise RuntimeError("Rust extension requires callable parse_article_with_metadata")
    first = "The main story opens with the latest news from the city."
    last = "These are the details of the plan unveiled by the council."
    article.set_html(f"<article><p>{first}</p><p>{last}</p></article>")
    with patch.object(emalpha_newspaper, "parse_article_with_metadata", wraps=extract) as probe:
        article.parse()
        if not probe.called or article.text != f"{first}\n\n{last}":
            raise RuntimeError("Rust Article adapter failed the offline extraction probe")


def parse(task):
    index, url, filename, language = task
    with gzip.open(filename, "rt", encoding="utf-8", newline="") as stream:
        html = stream.read()
    kwargs = {"parser_engine": "rust"} if engine_name == "rust" else {}
    attempts = 1
    start = time.perf_counter_ns()
    cpu = time.process_time_ns()
    try:
        if language is not None:
            kwargs["language"] = language
        article = Article(url, fetch_images=False, **kwargs)
        article.set_html(html)
        article.parse()
        # Match the consumer's saved-HTML retry. An exception is not an empty result.
        if language is not None and article.text == "":
            attempts += 1
            del kwargs["language"]
            article = Article(url, fetch_images=False, **kwargs)
            article.set_html(re.sub(r'lang="[A-Za-z-]+"', "", html))
            article.parse()
        title, body = article.title, article.text
        date = article.publish_date.isoformat() if article.publish_date else ""
        lang = article.meta_lang or ""
        status = "ok" if body else "empty"
    except Exception as exc:
        status = type(exc).__name__
        body = title = date = lang = ""
    elapsed = time.perf_counter_ns() - start
    cpu = time.process_time_ns() - cpu
    rss = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss
    return (index, status, digest(html), digest(title), digest(body), len(body), date,
            lang, elapsed, cpu, rss) + ((digest(url), language, attempts) if language is not None else ())


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("engine", choices=("python", "rust", "bundled"))
    parser.add_argument("package", type=Path, help="Checkout containing newspaper/")
    parser.add_argument("urls", type=Path)
    parser.add_argument("pages", type=Path)
    parser.add_argument("indices", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--workers", type=int, default=1)
    parser.add_argument("--caller-languages", type=Path,
                        help="One language per URL. Use the scraper's first two characters and empty-body retry.")
    args = parser.parse_args()
    if "NEWSPAPER_ENGINE" in os.environ:
        parser.error("Unset NEWSPAPER_ENGINE before comparing engines")
    urls = args.urls.read_text(encoding="utf-8").splitlines()
    indices = [int(i) for i in args.indices.read_text().splitlines()]
    if not indices or len(set(indices)) != len(indices) or not 0 <= min(indices) <= max(indices) < len(urls):
        parser.error("Expected unique, in-range indices")
    languages = None
    if args.caller_languages:
        languages = args.caller_languages.read_text(encoding="utf-8").splitlines()
        if len(languages) != len(urls) or any(not re.fullmatch("[a-zA-Z]{2}", languages[i][:2]) for i in indices):
            parser.error("Supply a language for every selected URL at the same index")
    if args.engine in ("rust", "bundled"):
        preflight_rust(args.package, args.engine)
    else:
        initialize("python", args.package)
        probe = Article("https://example.org/story", fetch_images=False)
        if getattr(probe.config, "parser_engine", "python") != "python":
            parser.error("Expected the pinned Python package, got a non-Python default")
    counts = Counter()
    tasks = ((i, urls[i], args.pages / f"{i}.gz",
              languages[i][:2] if languages is not None else None) for i in indices)
    with args.output.open("x", encoding="utf-8", newline="") as output:
        writer = csv.writer(output, delimiter="\t", lineterminator="\n")
        writer.writerow("index status html title body chars date lang ns cpu_ns rss".split()
                        + (["url", "requested", "attempts"] if languages is not None else []))
        start = time.perf_counter()
        with multiprocessing.get_context("spawn").Pool(args.workers, initialize,
                (args.engine, args.package)) as pool:
            for row in pool.imap_unordered(parse, tasks, chunksize=8):
                writer.writerow(row)
                counts[row[1]] += 1
        seconds = time.perf_counter() - start
    print(f"{args.engine} {len(indices)} pages {args.workers} workers {seconds:.3f}s "
          f"{len(indices)/seconds:.2f} pages/s including startup and reads")
    print("statuses", " ".join(f"{name}={counts[name]}" for name in sorted(counts)))


if __name__ == "__main__":
    main()
