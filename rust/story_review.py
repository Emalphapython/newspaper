"""Prepare, blind and score independent editorial reviews of saved article pairs.

See STORY_REVIEW.md for the review contract. Never fetch a page or call a model.
"""
import argparse
from collections import Counter, defaultdict
import gzip
import hashlib
from html.parser import HTMLParser
import json
from pathlib import Path
import re
import secrets
import subprocess
import sys
import unicodedata
from urllib.parse import parse_qsl, urlencode, urlsplit
import zlib

from language_gate import EXCLUSIONS, LANGUAGE, RETENTION_PERCENT, unique_fields, validate_review
from release_languages import REFERENCE, REQUIRED

MIN_PAIRED = 20


def require(ok, message):
    if not ok:
        raise ValueError(message)


def label(value):
    require(isinstance(value, str) and value == value.strip()
            and any(c.isprintable() and not c.isspace() for c in value),
            "expected nonempty trimmed string")
    return value


def handle(value):
    require(re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9._-]*", label(value)),
            "use an ASCII reviewer handle, e.g. reader-1")
    return value.lower()


def identifier(value):
    require(label(value).isprintable(), "identifier contains invisible characters")
    return value


def digest(text):
    return hashlib.sha256(text.encode("utf-8")).hexdigest()


def encode(value):
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":"))


def fingerprint(items):
    # Hash one row at a time to avoid copying the entire HTML corpus into a string.
    return digest(encode({key: digest(encode(row)) for key, row in items.items()}))


def load(path):
    return json.loads(path.read_text(encoding="utf-8"), object_pairs_hook=unique_fields)


def rows(path, default_id=False):
    result = {}
    with path.open(encoding="utf-8") as src:
        for n, line in enumerate(src, 1):
            try:
                row = json.loads(line, object_pairs_hook=unique_fields)
                if default_id:
                    row.setdefault("id", str(n))
                key = identifier(row["id"])
                require(key not in result, f"duplicate id {key}")
                result[key] = row
            except (ValueError, KeyError, AttributeError, TypeError) as error:
                raise ValueError(f"{path}:{n}: {error}") from error
    return result


def write(path, items):
    with path.open("x", encoding="utf-8") as dst:
        for item in items:
            print(encode(item), file=dst)


class Visible(HTMLParser):
    """Approximate static body text, leaving inline spans joined."""
    blocks = set("article aside br div footer h1 h2 h3 h4 h5 h6 header hr li p section td tr".split())
    skip = set("head script style template title noscript svg".split())
    void = set("area base br col embed hr img input link meta param source track wbr".split())

    def __init__(self):
        super().__init__()
        self.parts = []
        self.hidden = []

    def handle_starttag(self, tag, attrs):
        fields = dict(attrs)
        # HTML permits omitting </head> before body content and </p> before a new block.
        if self.hidden == ["head"] and tag not in self.skip | {"base", "link", "meta"}:
            self.hidden.clear()
        if self.hidden and self.hidden[-1] == "p" and tag in self.blocks - {"br"}:
            self.hidden.pop()
        if tag not in self.void and (tag in self.skip or "hidden" in fields
                or re.search(r"(?:display\s*:\s*none|visibility\s*:\s*hidden)",
                             fields.get("style") or "", re.I)):
            self.hidden.append(tag)
        elif self.hidden and tag == self.hidden[-1]:
            self.hidden.append(tag)
        if not self.hidden and tag in self.blocks:
            self.parts.append("\n")

    def handle_endtag(self, tag):
        if self.hidden:
            if tag == self.hidden[-1]:
                self.hidden.pop()
        elif tag in self.blocks:
            self.parts.append("\n")

    def handle_data(self, data):
        if not self.hidden:
            self.parts.append(data)

    @classmethod
    def extract(cls, html):
        parser = cls()
        try:
            parser.feed(html)
            parser.close()
        except AssertionError as error:
            raise ValueError(f"cannot read static HTML: {error}") from error
        return " ".join("".join(parser.parts).split())


def output(row, name):
    item = row[name]
    status = label(row["status" if name == "rust" else "python_status"])
    require(status in {"ok", "empty", "failed"} or name == "rust" and status == "unavailable",
            f"{name} has an unknown status")
    body, title = item["text"], item.get("title")
    require(isinstance(body, str) and (title is None or isinstance(title, str)),
            "expected text and optional title strings")
    require((status == "ok") == bool(body.strip()), f"{name} status and text disagree")
    if status == "ok":
        require(any(c.isprintable() and not c.isspace() for c in body), f"{name} has invisible text")
    return dict(text=body, title=title or "")


def language_history(paths):
    languages = set(REQUIRED)
    for prior in paths:
        previous = load(prior)["languages"]
        require(isinstance(previous, dict) and previous and all(LANGUAGE.fullmatch(k) for k in previous),
                f"{prior}: invalid language history")
        languages.update(previous)
    return languages


def observed_languages(pair):
    values = [pair.get("input_language")] + [(pair.get(k) or {}).get("language") for k in ("python", "rust")]
    for value in values:
        if value is None:
            continue
        require(isinstance(value, str), "invalid language")
        language = value.strip().lower().replace("_", "-")
        if language not in {"", "auto", "und", "mul", "zxx"}:
            require(LANGUAGE.fullmatch(language), "invalid detected language")
            yield language


def source_keys(source):
    url = urlsplit(source["url"])
    # Preserve the actual input URL for provenance. Ignore campaign tags for deduplication.
    query = [(k, v) for k, v in parse_qsl(url.query, keep_blank_values=True)
             if not k.lower().startswith("utm_") and k.lower() not in {"fbclid", "gclid"}]
    yield "url", url._replace(netloc=url.netloc.lower(), fragment="", query=urlencode(query)).geturl()
    yield "html", source["html_sha256"]
    if source["text"]:
        yield "visible", digest(source["text"])


def report_digest(text):
    normalized = unicodedata.normalize("NFKC", text).casefold()
    return digest(" ".join(normalized.split()))


def prepare(args):
    pairs = rows(args.pairs, default_id=True)
    require(pairs, "empty sample")
    languages = language_history(args.prior_gate)
    seen, prior_sources = set(), []
    for path in args.seen:
        previous = rows(path)
        prior_sources.append(fingerprint(previous))
        for source in previous.values():
            seen.update(source_keys(source))
    sources, swaps, reports = [], {}, set()
    for key, pair in pairs.items():
        require(re.fullmatch(r"[0-9]+", key), "use neutral numeric IDs or omit id for line numbers")
        url = label(pair.get("input_url") or pair["url"])
        parsed = urlsplit(url)
        require(parsed.scheme in {"http", "https"} and parsed.hostname and
                not any(c.isspace() or ord(c) < 32 or c == "\\" for c in url), f"{key}: invalid URL")
        sha = digest(pair["html"])
        require(pair["html_sha256"] == sha, f"{key}: HTML digest mismatch")
        require(pair["input_language"] is None or isinstance(pair["input_language"], str),
                f"{key}: invalid input language")
        language = (pair["input_language"] or "auto").lower()
        require(language == "auto" or LANGUAGE.fullmatch(language), f"{key}: invalid input language")
        require(pair["rust"]["engine"] == identifier(args.candidate) and
                pair.get("reference") == REFERENCE, f"{key}: engine or reference mismatch")
        languages.update(observed_languages(pair))
        for name in ("python", "rust"):
            output(pair, name)
        if pair["python_status"] == "ok":
            report = report_digest(pair["python"]["text"])
            require(report not in reports, f"{key}: duplicate normalized Python report")
            reports.add(report)
        source = dict(id=key, url=url, html_sha256=sha, text=Visible.extract(pair["html"]))
        keys = set(source_keys(source))
        require(seen.isdisjoint(keys), f"{key}: duplicate URL, HTML or visible text")
        seen.update(keys)
        sources.append(source)
        swaps[key] = bool(secrets.randbits(1))
    manifest = dict(candidate=args.candidate, reference=REFERENCE, scope=args.scope,
                    path=str(args.pairs.resolve()), pairs_sha256=fingerprint(pairs), swaps=swaps,
                    languages=dict.fromkeys(sorted(languages)), prior_sources_sha256=prior_sources)
    manifest["run_sha256"] = digest(encode(manifest))
    args.run.mkdir(mode=0o700)
    originals = args.run / "originals"
    originals.mkdir()
    for pair in pairs.values():
        with gzip.open(originals / (pair["html_sha256"] + ".txt.gz"), "xb") as out:
            out.write(pair["html"].encode("utf-8"))
    write(args.run / "sources.jsonl", sources)
    write(args.run / "manifest.json", [manifest])


def check_anchors(text, quotes, key):
    """A single passage cannot be counted as several independent pieces of evidence."""
    spans = []
    for quote in quotes:
        start = text.find(label(quote))
        end = start + len(quote)
        require(start >= 0 and sum(c.isalnum() for c in quote) >= 2
                and all(end <= a or b <= start for a, b in spans),
                f"{key}: supply distinct, non-overlapping exact quotes with context")
        spans.append((start, end))


def packets(run, facts_path):
    manifest = load(run / "manifest.json")
    run_sha256 = manifest.pop("run_sha256")
    require(run_sha256 == digest(encode(manifest)), "run manifest changed")
    pairs = rows(Path(manifest["path"]), default_id=True)
    require(manifest["pairs_sha256"] == fingerprint(pairs), "paired inputs or outputs changed")
    sources = rows(run / "sources.jsonl")
    labels = rows(facts_path)
    require(sources.keys() == pairs.keys() == labels.keys(), "need one source decision per sampled id")
    labels_sha256 = fingerprint(labels)
    blind = {}
    for key, row in labels.items():
        source, pair = sources[key], pairs[key]
        require(source.keys() == {"id", "url", "html_sha256", "text"}
                and row["html_sha256"] == source["html_sha256"] == pair["html_sha256"]
                and source["text"] == Visible.extract(pair["html"])
                and source["url"] == (pair.get("input_url") or pair["url"]), f"{key}: source changed")
        with gzip.open(run / "originals" / (pair["html_sha256"] + ".txt.gz"), "rb") as original:
            data = pair["html"].encode("utf-8")
            require(original.read(len(data) + 1) == data, f"{key}: original changed")
        handle(row["analyst"])
        require(LANGUAGE.fullmatch(row["language"]), f"{key}: invalid story language")
        common = {"id", "html_sha256", "analyst", "language"}
        if "exclusion_reason" in row:
            require(row.keys() == common | {"exclusion_reason", "note", "original_checked"}
                    and row["original_checked"] is True and row["exclusion_reason"] in EXCLUSIONS,
                    f"{key}: check the original before excluding a page")
            label(row["note"])
            continue
        facts = row["facts"]
        require(row.keys() == common | {"story", "facts"} and isinstance(facts, list) and facts,
                f"{key}: missing story or facts")
        seen = set()
        for fact in facts:
            require(fact.keys() == {"fact", "severity", "quote"} and label(fact["fact"]) not in seen
                    and fact["severity"] in {"critical", "material"}, f"{key}: invalid fact")
            seen.add(fact["fact"])
        check_anchors(source["text"], [fact["quote"] for fact in facts], key)
        a, b = output(pair, "python"), output(pair, "rust")
        if manifest["swaps"][key]:
            a, b = b, a
        packet = dict(id=key, url=source["url"], language=row["language"], story=label(row["story"]),
                      facts=facts, A=a, B=b)
        packet["token"] = digest(encode([packet, run_sha256, labels_sha256]))
        blind[key] = packet
    return manifest, pairs, labels, blind


def blind(args):
    _, _, labels, packets_by_id = packets(args.run, args.facts)
    write(args.run / "facts.jsonl", labels.values())
    write(args.run / "blind.jsonl", packets_by_id.values())


def decision(review, packet, side):
    verdict, text = review[side], packet[side]["text"]
    key = packet["id"]
    require(verdict.keys() == {"identity", "hits", "noise", "intrusions", "note"},
            f"{key} {side}: incomplete verdict")
    label(verdict["note"])
    identity, noise = verdict["identity"], verdict["noise"]
    require(identity in {"target", "wrong_story", "empty", "uncertain"}
            and (identity == "empty") == (not text.strip()), f"{key} {side}: invalid identity")
    hits, extra = verdict["hits"], verdict["intrusions"]
    require(isinstance(hits, list) and len(hits) == len(packet["facts"]) and isinstance(extra, list),
            f"{key} {side}: invalid fact evidence")
    check_anchors(text, [q for q in hits if q is not None] + extra, f"{key} {side}")
    require(noise in {"clean", "harmless", "harmful"} and bool(extra) == (noise == "harmful")
            and (identity != "empty" or noise == "clean")
            and (identity != "wrong_story" or (extra and not any(hits))), f"{key} {side}: invalid noise")
    return identity, tuple(hits), noise, tuple(sorted(extra))


def resolve(packet, analyst, reviews):
    key = packet["id"]
    names = {handle(analyst)}
    votes = []
    for ledger in reviews:
        if key not in ledger:
            votes.append(None)
            continue
        review = ledger[key]
        require(review.keys() == {"id", "token", "reviewer", "A", "B"}
                and review["token"] == packet["token"], f"{key}: wrong review packet")
        name = handle(review["reviewer"])
        require(name not in names, f"{key}: reviewers and analyst must be distinct")
        names.add(name)
        vote = tuple(decision(review, packet, side) for side in "AB")
        require(packet["A"] != packet["B"] or vote[0] == vote[1],
                f"{key}: identical outputs have contradictory judgments")
        votes.append(vote)
    first, second, third = votes
    if third is not None:
        require(first and second and first != second, f"{key}: no disagreement to adjudicate")
    if not first or not second:
        return None
    if first != second and (third is None or third not in (first, second)):
        return None
    chosen = third or first
    return None if any(v[0] == "uncertain" for v in chosen) else chosen


def tally(counts, verdict, facts):
    identity, hits, noise, extras = verdict
    counts[identity] += 1
    counts[noise] += 1
    counts["retained"] += int(identity == "target" and all(hits))
    supported = sum(hit is not None for hit in hits)
    counts["supported"] += supported
    counts["missed"] += len(facts) - supported
    counts["intrusions"] += len(extras)
    counts["critical_losses"] += sum(not hit and fact["severity"] == "critical"
                                     for hit, fact in zip(hits, facts))


def ratio(numerator, denominator):
    return numerator / denominator if denominator else None


def metrics(counts):
    resolved = counts["target"] + counts["wrong_story"] + counts["empty"]
    tp, fn, fp = counts["supported"], counts["missed"], counts["intrusions"]
    stats = {k: counts[k] for k in ("target", "wrong_story", "empty", "retained", "critical_losses",
                                    "clean", "harmless", "harmful", "supported", "missed", "intrusions")}
    stats.update(identity_rate=ratio(counts["target"], resolved),
                 retention_rate=ratio(counts["retained"], resolved),
                 precision=ratio(tp, tp + fp), recall=ratio(tp, tp + fn),
                 f2=ratio(5 * tp, 5 * tp + 4 * fn + fp))
    return stats


def failures(stats, eligible, pending, minimum=MIN_PAIRED):
    result = []
    if eligible - pending < minimum:
        result.append("insufficient_eligible_reviews")
    if pending:
        result.append("unresolved_reviews")
    resolved = eligible - pending
    if 1000 * stats["target"] < 995 * resolved:
        result.append("identity_below_threshold")
    if 100 * stats["retained"] < RETENTION_PERCENT * resolved:
        result.append("retention_below_threshold")
    if resolved and (stats["precision"] is None or stats["precision"] < 0.90):
        result.append("precision_below_threshold")
    if stats["critical_losses"]:
        result.append("critical_loss")
    if stats["wrong_story"]:
        result.append("wrong_story")
    return result


def input_key(row):
    return row.get("input_url") or row["url"], row["html_sha256"]


def caller_files(repo, commit):
    """Read only committed files. Disable replacement objects and partial-clone fetches."""
    def read(*args):
        cmd = ["git", "--no-lazy-fetch", "--no-replace-objects", "-C", str(repo), "cat-file", *args]
        result = subprocess.run(cmd, capture_output=True, check=False)
        require(result.returncode == 0, f"missing local caller object {args[-1]}")
        return result.stdout.decode("utf-8")

    require(read("-t", commit).strip() == "commit", "caller revision must be a commit")
    return read("blob", commit + ":requirements.txt"), read("blob", commit + ":shadow/cli.rs")


def caller_pin(repo, commit, candidate):
    if repo is None and commit is None:
        return None
    require(repo is not None and re.fullmatch("[0-9a-f]{40}", commit or ""),
            "provide --caller-repo and the full --caller-commit SHA for the capture window")
    requirements, cli = caller_files(repo, commit)
    pins = [line.strip() for line in requirements.splitlines() if re.match(r"\s*newspaper3k\b", line, re.I)]
    require(pins == [f"newspaper3k @ git+https://github.com/Emalphapython/newspaper.git@{REFERENCE}"],
            "caller requirements do not uniquely pin the expected Python fork")
    require(re.findall(r'"engine"\s*:\s*"([^"]+)"', cli) == [candidate],
            "caller shadow engine does not match the candidate")
    return dict(commit=commit, requirements_sha256=digest(requirements), shadow_cli_sha256=digest(cli))


def check_captures(indexes, candidate, pairs, languages):
    """A URL and digest alone cannot establish which parser outputs were reviewed."""
    expected = {input_key(pair): pair for pair in pairs.values()}
    missing = set(expected)
    files = []
    for index in indexes:
        for stamp, name in load(index):
            path = (index.parent / name).resolve()
            require(index.parent.resolve() in path.parents, "capture outside index directory")
            data = path.read_bytes()
            files.append((stamp, hashlib.sha256(data).hexdigest()))
            capture = json.loads(data, object_pairs_hook=unique_fields)
            require(capture["schema"] == 2, "expected schema-2 paired captures")
            for attempt in capture["articles"]:
                languages.update(observed_languages(attempt))
                key = attempt.get("input_url") or attempt.get("url"), attempt.get("html_sha256")
                pair = expected.get(key)
                if pair is None:
                    continue
                engine = (attempt.get("rust") or {}).get("engine")
                require(isinstance(engine, str) and engine == engine.strip()
                        and engine.casefold() not in {"", "unknown", "unavailable"},
                        f"{pair['id']}: unattributed retry of a sampled input")
                if engine != candidate:
                    continue
                require(("reference" not in attempt or attempt["reference"] == REFERENCE)
                        and (attempt["input_language"] or "auto") == (pair["input_language"] or "auto")
                        and attempt["python_status"] == pair["python_status"]
                        and attempt["status"] == pair["status"]
                        and all(output(attempt, k) == output(pair, k) for k in ("python", "rust")),
                        f"{pair['id']}: conflicting capture or retry for this candidate")
                missing.discard(key)
    require(not missing, f"{len(missing)} sampled inputs have no matching attempt")
    return digest(encode(files))


def paired_gate(args, manifest, labels, expected, losses, reviews):
    if not args.release_reviews:
        return None
    require(args.index, "--release-reviews requires --index")
    readers = {handle(row["analyst"]) for row in labels.values()}
    readers.update(handle(v["reviewer"]) for ledger in reviews for v in ledger.values())
    with args.release_reviews.open(encoding="utf-8") as ledger:
        for n, line in enumerate(ledger, 1):
            review = json.loads(line, object_pairs_hook=unique_fields)
            validate_review(review, manifest["candidate"], REFERENCE)
            key = expected.pop(input_key(review), None)
            require(key is not None, f"unexpected or duplicate paired review at line {n}")
            label_row = labels[key]
            require(review["language"] == label_row["language"]
                    and review.get("exclusion_reason") == label_row.get("exclusion_reason"),
                    f"{key}: mismatched review language or exclusion")
            require(handle(review["reviewer"]) not in readers,
                    f"{key}: paired reviewer must be independent of all source and blind reviewers")
            # Shared omissions may pass relative parity but still fail the source review.
            require(key not in losses or review["outcome"] != "retained",
                    f"{key}: paired retention conflicts with lost reference reporting")
    require(not expected, "missing paired review for a sampled case")
    command = [sys.executable, str(Path(__file__).with_name("release_languages.py")),
               str(args.release_reviews), "--candidate", manifest["candidate"]]
    for path in args.index:
        command.extend(["--index", str(path)])
    for path in [args.run / "manifest.json", *args.prior_gate]:
        command.extend(["--prior-gate", str(path)])
    gate = subprocess.run(command, capture_output=True, text=True, check=False)
    require(gate.returncode in (0, 1), f"invalid paired gate evidence: {gate.stderr.strip()}")
    return json.loads(gate.stdout)


def comparison_gap(pair, python):
    if pair["python_status"] == "failed" or pair["status"] in {"failed", "unavailable"}:
        return "failed_pairs"
    if pair["python_status"] == "empty":
        return "python_empty"
    if python and (python[0] != "target" or not any(python[1])):
        return "python_no_reporting"
    return None


def score(args):
    manifest, pairs, labels, packets_by_id = packets(args.run, args.run / "facts.jsonl")
    require(rows(args.run / "blind.jsonl") == packets_by_id, "blind packets changed")
    reviews = [rows(args.first), rows(args.second), rows(args.adjudications) if args.adjudications else {}]
    require(all(r.keys() <= packets_by_id.keys() for r in reviews), "review of unknown or excluded case")
    languages = language_history(args.prior_gate) | manifest["languages"].keys()
    caller = caller_pin(args.caller_repo, args.caller_commit, manifest["candidate"])
    captures = None
    if args.index:
        captures = check_captures(args.index, manifest["candidate"], pairs, languages)
    eligible, pending = Counter(), Counter()
    excluded, reference, candidate = defaultdict(Counter), defaultdict(Counter), defaultdict(Counter)
    source_total, source_pending = Counter(), Counter()
    paired_candidate = defaultdict(Counter)
    operational = defaultdict(Counter)
    unresolved, issues, losses, expected = [], {}, set(), {}
    for key, row in labels.items():
        pair = pairs[key]
        language = row["language"]
        languages.add(language)
        if "exclusion_reason" in row:
            excluded[language][row["exclusion_reason"]] += 1
            expected[input_key(pair)] = key
            continue
        source_total[language] += 1
        result = resolve(packets_by_id[key], row["analyst"], reviews)
        if result and manifest["swaps"][key]:
            result = result[::-1]
        python, rust = result or (None, None)
        gap = comparison_gap(pair, python)
        ops = operational[language]
        if gap:
            ops[gap] += 1
        else:
            eligible[language] += 1
            expected[input_key(pair)] = key
        if result is None:
            source_pending[language] += 1
            pending[language] += int(not gap)
            unresolved.append(key)
            continue
        # Independent source quality covers every usable story, including a double miss.
        tally(reference[language], python, row["facts"])
        tally(candidate[language], rust, row["facts"])
        if not gap:
            tally(paired_candidate[language], rust, row["facts"])
            if rust[0] != "target" or any(a and not b for a, b in zip(python[1], rust[1])):
                losses.add(key)
        elif gap == "python_empty" and rust[0] == "target" and all(rust[1]) and not rust[3]:
            ops["recovered"] += 1
        if rust[0] != "target" or not all(rust[1]) or rust[3]:
            issues[key] = dict(identity=rust[0], intrusions=len(rust[3]),
                               missing=[i for i, hit in enumerate(rust[1], 1) if not hit])
    gate = paired_gate(args, manifest, labels, expected, losses, reviews)
    if gate is not None:
        languages.update(gate["languages"])
    report = {}
    for language in sorted(languages):
        stats = metrics(candidate[language])
        paired = metrics(paired_candidate[language])
        n, missing = eligible[language], pending[language]
        ops = operational[language]
        total, waiting = source_total[language], source_pending[language]
        source_failures = failures(stats, total, waiting, minimum=0)
        paired_failures = failures(paired, n, missing)
        holds = sorted(set(source_failures + paired_failures))
        if ops["failed_pairs"]:
            holds.append("failed_pairs")
        report[language] = dict(eligible=n, resolved=n - missing, excluded=dict(excluded[language]),
                                source_eligible=total, source_resolved=total - waiting,
                                missing_paired=max(0, MIN_PAIRED - (n - missing)),
                                failed_pairs=ops["failed_pairs"], python_empty=ops["python_empty"],
                                python_no_reporting=ops["python_no_reporting"], recovered=ops["recovered"],
                                python=metrics(reference[language]), rust=stats, paired_rust=paired,
                                source_failures=source_failures, paired_failures=paired_failures, failures=holds)
    blockers = []
    if caller is None:
        blockers.append("caller_pin_required")
    if manifest["scope"] != "independent_holdout":
        blockers.append("development_sample")
    if gate is None:
        blockers.append("paired_gate_required")
    elif not gate["pass"]:
        blockers.append("paired_gate_failed")
    if unresolved:
        blockers.append("unresolved_reviews")
    if any(r["failures"] for r in report.values()):
        blockers.append("language_requirements_incomplete")
    result = dict(sample=len(labels), candidate=manifest["candidate"], reference=REFERENCE,
                  scope=manifest["scope"], languages=report, unresolved=unresolved, candidate_issues=issues,
                  paired_gate=gate, blockers=blockers, caller=caller, capture_sha256=captures,
                  min_paired_per_language=MIN_PAIRED,
                  run_sha256=digest(encode(manifest)), labels_sha256=fingerprint(labels),
                  review_sha256=[fingerprint(ledger) for ledger in reviews])
    print(json.dumps({**result, "pass": not blockers}, indent=2, sort_keys=True))
    return int(bool(blockers))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(required=True)
    prep = commands.add_parser("prepare")
    prep.add_argument("pairs", type=Path)
    prep.add_argument("run", type=Path)
    prep.add_argument("--candidate", required=True)
    prep.add_argument("--scope", required=True, choices=("development", "independent_holdout"))
    prep.add_argument("--seen", type=Path, action="append", default=[], help="previous sources.jsonl")
    prep.add_argument("--prior-gate", type=Path, action="append", default=[],
                      help="freeze previous language names")
    prep.set_defaults(action=prepare)
    send = commands.add_parser("blind")
    send.add_argument("run", type=Path)
    send.add_argument("facts", type=Path)
    send.set_defaults(action=blind)
    grade = commands.add_parser("score")
    grade.add_argument("run", type=Path)
    grade.add_argument("first", type=Path)
    grade.add_argument("second", type=Path)
    grade.add_argument("--adjudications", type=Path)
    grade.add_argument("--prior-gate", type=Path, action="append", default=[])
    grade.add_argument("--index", type=Path, action="append", default=[], help="paired capture index")
    grade.add_argument("--release-reviews", type=Path, help="independent language_gate.py review ledger")
    grade.add_argument("--caller-repo", type=Path, help="local news_scraper_python checkout")
    grade.add_argument("--caller-commit", help="full caller commit deployed for this capture window")
    grade.set_defaults(action=score)
    args = parser.parse_args()
    try:
        return args.action(args)
    except (ValueError, KeyError, OSError, EOFError, TypeError, AttributeError, RecursionError, zlib.error) as error:
        parser.error(str(error))


if __name__ == "__main__":
    raise SystemExit(main())
