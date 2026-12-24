"""Compare original Newspaper with Rust through the public API, offline."""
import argparse
import json
from pathlib import Path
import resource
import statistics
import sys
import time

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))
from newspaper import Article

parser = argparse.ArgumentParser()
parser.add_argument("engine", choices=["python", "rust"])
parser.add_argument("--compare", type=Path, help="Results JSON from a reference run")
parser.add_argument("--runs", type=int, default=3)
parser.add_argument("--output", type=Path, required=True)
parser.add_argument("--language", default="en", help="Use auto for HTML language")
args = parser.parse_args()
files = sorted((ROOT / "tests/data/html").glob("*.html"))
if args.compare and args.compare.resolve() == args.output.resolve():
    parser.error("Choose an output separate from the reference")
if not files or args.runs < 1:
    parser.error("Need fixtures and at least one pass")
options = {} if args.language == "auto" else {"language": args.language}
results = {}
for run in range(args.runs):
    times = []
    for path in files:
        data = path.read_bytes()
        start = time.perf_counter()
        a = Article("https://example.org/article", fetch_images=False,
                    parser_engine=args.engine, **options)
        a.set_html(data)
        a.parse()
        times.append(time.perf_counter() - start)
        row = [a.title, a.text, str(a.publish_date)]
        if run and row != results[path.name]:
            raise ValueError("Unstable output for " + path.name)
        results[path.name] = row
        del a
    print(args.engine, len(files), "pages", round(len(times)/sum(times), 2),
          "pages/s, median ms", round(statistics.median(times)*1000, 2),
          "p95 ms", round(sorted(times)[int(.95*len(times))]*1000, 2),
          "peak RSS MiB", round(resource.getrusage(resource.RUSAGE_SELF).ru_maxrss /
                                (1048576 if sys.platform == "darwin" else 1024), 2),
          "nonempty", sum(bool(row[1]) for row in results.values()), flush=True)
args.output.write_text(json.dumps(results, ensure_ascii=False))


if args.compare:
    reference = json.loads(args.compare.read_text())
    if reference.keys() != results.keys():
        parser.error("Reference and current fixture lists differ")
    for index, field in enumerate(("title", "text", "publish_date")):
        mismatches = [name for name in results
                      if reference[name][index] != results[name][index]]
        print(field, "exact matches", len(results) - len(mismatches), "/", len(results))
    print("Changed empty-body outcome", [
        name for name in results if bool(reference[name][1]) != bool(results[name][1])
    ])
