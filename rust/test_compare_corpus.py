"""Offline CLI tests with a tiny checkout and a stand-in extension."""
import csv
import gzip
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest


SCRIPT = Path(__file__).with_name("compare_corpus.py").resolve()
ARTICLE = """
from types import SimpleNamespace
class Article:
    title = meta_lang = ''
    publish_date = None
    def __init__(self, url, fetch_images, parser_engine='python'):
        self.config = SimpleNamespace(parser_engine=parser_engine)
    def set_html(self, html):
        self.html = html
    def parse(self):
        from emalpha_newspaper import parse_article_with_metadata
        self.text = parse_article_with_metadata(self.html)[1]
"""
EXTENSION = """
def parse_article_with_metadata(html):
    if html == 'bad':
        raise ValueError()
    return '', html.replace('<article><p>', '').replace('</p><p>', '\\n\\n').replace('</p></article>', ''), None, ''
"""


class ComparisonTests(unittest.TestCase):
    def compare(self, article=ARTICLE, extension=EXTENSION, engine="rust", caller=False):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        d = Path(tmp.name)
        (d / 'newspaper').mkdir()
        (d / 'newspaper/__init__.py').write_text(article)
        if engine == "bundled":
            (d / 'newspaper/emalpha_newspaper.py').write_text(extension)
        else:
            (d / 'emalpha_newspaper.py').write_text(extension)
        (d / 'urls').write_text('https://example.org/\n' * 3)
        (d / 'ids').write_text('0\n1\n2\n')
        for i, body in enumerate((b'body', b'', b'bad')):
            (d / f'{i}.gz').write_bytes(gzip.compress(body))
        if caller:
            (d / 'languages').write_text("en-US\nes\nde\n")
            (d / '1.gz').write_bytes(gzip.compress(b'<p lang="en">news</p>'))
        self.output = d / 'results'
        return subprocess.run([sys.executable, '-I', SCRIPT, engine, d, 'urls', d,
                               'ids', self.output, *(['--caller-languages', 'languages'] if caller else [])], cwd=d, text=True, capture_output=True,
                              timeout=15)

    def test_bundle_must_use_native_parser_by_default(self):
        article = ARTICLE.replace("from emalpha_newspaper", "from .emalpha_newspaper")
        bad = self.compare(article=article, engine="bundled")
        self.assertNotEqual(bad.returncode, 0)
        self.assertFalse(self.output.exists())
        good = self.compare(article=article.replace("parser_engine='python'", "parser_engine='rust'"),
                            engine="bundled")
        self.assertEqual(good.returncode, 0, good.stderr)

    def test_invalid_setup_aborts_before_output(self):
        cases = [
            (ARTICLE.replace('parser_engine=parser_engine', "parser_engine='python'"), EXTENSION),
            (ARTICLE.replace('parse_article_with_metadata(self.html)[1]', 'self.html'), EXTENSION),
            (ARTICLE, "raise ImportError('broken wheel')"),
            (ARTICLE, 'parse_article_with_metadata = None'),
            (ARTICLE, EXTENSION.replace("return '', html.", "return '', ''."))
        ]
        for article, extension in cases:
            with self.subTest(article=article, extension=extension):
                result = self.compare(article, extension)
                self.assertNotEqual(result.returncode, 0)
                self.assertFalse(self.output.exists())

    def test_caller_language_fallback_and_input_identity(self):
        import hashlib
        article = ARTICLE.replace("fetch_images, parser", "fetch_images, language=None, parser")
        article = article.replace("self.text = parse_article", """
        if language := getattr(self, 'language', None):
            if language == 'es':
                self.text = ''
                return
            if language == 'en':
                self.title = 'English'
        self.text = parse_article""").replace("self.config =", "self.language = language; self.config =")
        result = self.compare(article=article, caller=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        with self.output.open() as stream:
            rows = list(csv.DictReader(stream, delimiter='\t'))
        sha = lambda s: hashlib.sha256(s.encode()).hexdigest()
        self.assertEqual(rows[0]["url"], sha("https://example.org/"))
        self.assertEqual(rows[0]["requested"], "en")
        self.assertEqual(rows[0]["title"], sha("English"))
        self.assertEqual(rows[1]["body"], sha("<p >news</p>"))
        self.assertEqual(rows[1]["html"], sha('<p lang="en">news</p>'))
        self.assertEqual([r["attempts"] for r in rows], ["1", "2", "1"])
        self.assertEqual(rows[2]["status"], "ValueError")

    def test_statuses_and_unchanged_columns(self):
        result = self.compare()
        self.assertEqual(result.returncode, 0, result.stderr)
        with self.output.open() as stream:
            rows = csv.DictReader(stream, delimiter='\t')
            self.assertEqual(rows.fieldnames, 'index status html title body chars date lang ns cpu_ns rss'.split())
            self.assertEqual([r['status'] for r in rows], ['ok', 'empty', 'ValueError'])
        for status in ('ok', 'empty', 'ValueError'):
            self.assertIn(f'{status}=1', result.stdout)


if __name__ == '__main__':
    unittest.main()
