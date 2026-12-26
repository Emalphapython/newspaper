"""Screen schema 2 paired captures from a private JSON index of [timestamp, filename] rows.

Language buckets describe the caller's requested setting. Automatic captures
need language evidence from both parsers for a shared resolved language.
The flags identify candidates for review. On retries the reference points to
the latest comparable attempt. Retry flags summarize the capture history.
"""
from __future__ import annotations

import argparse
import collections
from dataclasses import dataclass
import hashlib
import json
import unicodedata
from pathlib import Path


def clean(text):
    normalized = unicodedata.normalize('NFC', unicodedata.normalize('NFKC', text).casefold())
    result = []
    in_word = False
    for char in normalized:
        if char.isalnum():
            in_word = True
        elif not (in_word and unicodedata.category(char).startswith('M')):
            in_word = False
            continue
        result.append(char)
    return ''.join(result)


def screen(texts):
    short, long = sorted(texts, key=len)
    if not short:
        return {'python_only' if texts[0] else 'rust_only' if texts[1] else 'both_empty'}

    flags = set()
    if len(short) * 3 < len(long):
        flags.add('length_gap')
    if len(short) >= 40 and short != long:
        # Each distinct span contributes once, even in a repeated menu or ad.
        left, right = ({text[i:i + 8] for i in range(len(text) - 7)} for text in texts)
        if len(left & right) * 4 < max(len(left), len(right)):
            flags.add('low_overlap')
    return flags


@dataclass
class Attempt:
    flags: set
    fingerprints: tuple
    outcome: tuple | None
    reference: tuple


def language_tag(parser):
    value = (parser.get('language') or '').strip().lower().replace('_', '-').split('-', 1)[0]
    return '' if value in ('auto', 'und') else value


def screen_attempt(row, group, html_hash, reference):
    statuses = row.get('python_status'), row.get('status')
    parsers = row.get('python'), row.get('rust')
    flags = set()
    if not html_hash:
        flags.add('missing_html_hash')
    if any(parser is None for parser in parsers) or group[0] == 'unavailable' or 'unavailable' in statuses:
        flags.add('unavailable')
    if 'unavailable' in flags or any(status not in ('ok', 'empty') for status in statuses):
        flags.add('error')
    if flags:
        return Attempt(flags, (), None, reference)

    texts = tuple(clean(parser.get('text') or '') for parser in parsers)
    flags = screen(texts)
    hints = tuple(map(language_tag, parsers)) if group[1] == 'auto' else ()
    if hints and (not all(hints) or hints[0] != hints[1]):
        flags.add('language_ambiguous')
    digests = tuple(hashlib.sha256(text.encode()).digest() for text in texts)
    fingerprints = tuple(
        (group, parser, digest)
        for parser, text, digest in zip(('python', 'rust'), texts, digests)
        if len(text) >= 40
    )
    return Attempt(flags, fingerprints, (statuses, digests, hints), reference)


def audit(index):
    rows = {}
    for stamp, name in sorted(json.loads(index.read_text(encoding='utf-8'))):
        archive = json.loads((index.parent / name).read_bytes())
        if archive['schema'] != 2:
            raise ValueError(f'{name}: expected schema 2 paired attempts')
        for i, row in enumerate(archive['articles']):
            url = row.get('input_url') or row['url']
            requested = (row.get('input_language') or '').strip()
            group = ((row.get('rust') or {}).get('engine') or 'unavailable',
                     'auto' if not requested or requested.lower() == 'auto' else requested)
            html_hash = row.get('html_sha256')
            key = group, url, html_hash or (name, i)
            attempt = screen_attempt(row, group, html_hash, (name, i, stamp))
            previous = rows.get(key)
            if previous is not None:
                # Preserve the latest comparable result when a retry fails.
                retry_flags = previous.flags & {'retry_changed', 'retry_error'}
                if previous.outcome is not None and attempt.outcome is not None:
                    if previous.outcome != attempt.outcome:
                        retry_flags.add('retry_changed')
                elif previous.outcome is not None or attempt.outcome is not None:
                    retry_flags.add('retry_error')
                    if attempt.outcome is None:
                        attempt = previous
                attempt.flags.update(retry_flags)
            rows[key] = attempt

    repeats = collections.defaultdict(set)
    for (_, url, _), attempt in rows.items():
        for fingerprint in attempt.fingerprints:
            repeats[fingerprint].add(url)

    for (group, _, _), attempt in rows.items():
        for fingerprint in attempt.fingerprints:
            if len(repeats[fingerprint]) >= 3:
                attempt.flags.add(fingerprint[1] + '_repeated')
        yield group, attempt.flags, *attempt.reference


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('index', type=Path)
    parser.add_argument('--review', action='store_true', help='Include archive and row references')
    args = parser.parse_args()
    totals = collections.defaultdict(collections.Counter)
    for group, flags, name, i, stamp in audit(args.index):
        totals[group].update(['captures', *flags])
        if args.review and flags:
            print(json.dumps([stamp, *group, name, i, sorted(flags)]))
    for group, counts in sorted(totals.items()):
        print(*group, json.dumps(counts, sort_keys=True))
