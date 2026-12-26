"""Exercise the opt-in Rust wheel against saved inputs through Article.

With the wheel and the fork's Python dependencies installed, run
`python rust/test_compatibility.py` from the repository root. Add `--report`
to print exact field comparisons for the saved cases as JSON.
"""

import json
from pathlib import Path
import sys
import unittest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))

from newspaper import Article

DATA = ROOT / "tests" / "data"
ENGINES = ("python", "rust")
EXAMPLE_URL = "https://example.org/article"
SAVED_CASES = (
    (
        "upworthy.com1",
        "upworthy.com1",
        "http://upworthy.com/what-a-service-dog-really-thinks-of-the-injured-vet-who-owns-him?c=tpstream",
        "en",
        "What A Service Dog Really Thinks Of The Injured Vet Who Owns Him",
    ),
    (
        "bhg.com1",
        "bhg.com1",
        "http://bhg.com/thanksgiving/indoor-decorating/centerpiece-and-tabletop-decoration-ideas-fall/",
        "en",
        "Centerpiece and Tabletop Decoration Ideas for Fall",
    ),
    (
        "spanish_article",
        "spanish",
        "http://ultimahora.es/mallorca/noticia/noticias/local/fiscalia-anticorrupcion-estudia-recurre-imputacion-infanta.html",
        "es",
        "Anticorrupción decidirá en Madrid si recurre la imputación de la Infanta",
    ),
    (
        "chinese_article",
        "chinese",
        "http://news.sohu.com/20050601/n225789219.shtml",
        "zh",
        "港特首梁振英就住宅违建事件道歉",
    ),
)

ENGLISH = (
    "There is a loss of power in the town.",
    "It was a storm and the roads are now open.",
)
SPANISH = (
    "Esta es una noticia de la ciudad y de sus vecinos",
    "La gente de la ciudad dice que todo está listo para el regreso",
)


def parse(engine, html, url=EXAMPLE_URL, language=None):
    options = {} if language is None else {"language": language}
    article = Article(url, fetch_images=False, parser_engine=engine, **options)
    article.set_html(html)
    article.parse()
    return article


def read_fixture(html_name, text_name):
    html = (DATA / "html" / f"{html_name}.html").read_bytes()
    text = (DATA / "text" / f"{text_name}.txt").read_bytes().decode("utf-8")
    return html, text


def paragraphs(text):
    return text.split("\n\n") if text else []


def publication_date(article):
    return article.publish_date.isoformat() if article.publish_date else None


def report():
    rows = []
    for html_name, text_name, url, language, _ in SAVED_CASES:
        html, expected = read_fixture(html_name, text_name)
        reference = paragraphs(expected)
        legacy, native = (parse(engine, html, url, language) for engine in ENGINES)
        row = {
            "fixture": html_name,
            "url": url,
            "language": language,
            "title_equal": native.title == legacy.title,
            "text_equal": native.text == legacy.text,
            "publish_date_equal": publication_date(native) == publication_date(legacy),
            "reference_paragraph_count": len(reference),
        }
        for engine, article in zip(ENGINES, (legacy, native)):
            actual = paragraphs(article.text)
            row[engine] = {
                "title": article.title,
                "publish_date": publication_date(article),
                "meta_language": article.meta_lang,
                "empty_text": not article.text,
                "text_matches_reference": article.text == expected,
                "paragraph_count": len(actual),
                "opening_paragraph_matches": actual[:1] == reference[:1],
                "closing_paragraph_matches": actual[-1:] == reference[-1:],
            }
        rows.append(row)
    print(json.dumps(rows, ensure_ascii=False, indent=2))


class ArticleCompatibility(unittest.TestCase):
    def test_archive_reader_is_explicit_and_checks_title(self):
        from emalpha_newspaper import archived_body

        html = (
            '<script type="application/ld+json">'
            '{"@type":"NewsArticle","headline":"A council vote",'
            '"isAccessibleForFree":false,"articleBody":"The vote passed."}</script>'
        )
        self.assertEqual(archived_body(html, "A council vote"), "The vote passed.")
        self.assertIsNone(archived_body(html, "An unrelated report"))

    def test_unpaired_surrogate_uses_caller_error_contract(self):
        from newspaper.article import ArticleException
        with self.assertRaisesRegex(ArticleException, "Unicode"):
            parse("rust", "<article><p>A malformed story.\ud800</p></article>")

    def test_access_retry_and_date_filter(self):
        story = (
            '<meta property="article:published_time" content="2021-07-01T1230Z">'
            '<article><p>The town is now in a state of emergency after the storm hit the region.</p></article>'
        )
        for engine in ENGINES:
            for language in ("en", None):
                with self.subTest(engine=engine, language=language):
                    for denied in (
                        "<article><p>Access denied</p></article>",
                        "<main><p>Accept cookies to continue.</p></main>",
                        "<title>Just a moment...</title><p>Enable JavaScript and cookies to continue.</p>",
                    ):
                        self.assertEqual(parse(engine, denied, language=language).text, "")
                    result = parse(engine, story, language=language)
                    self.assertIn("state of emergency", result.text)
                    self.assertEqual(publication_date(result), "2021-07-01T12:30:00+00:00")

    def test_heading_uses_the_visible_headline_without_its_caption(self):
        # The publisher labels the first span itemprop=name and the second
        # span class=caption. The fork instead selects the SEO title.
        html = (DATA / "html" / "tnr.com1.html").read_bytes()
        self.assertEqual(parse("rust", html, language="en").title,
                         "I Wish Someone Had Told Me This Before I Became a Politician")

    def test_editorial_content_over_bios_and_promotions(self):
        # The legacy parser chooses only a bio on two of these pages.
        cases = [
            ("thekitchn.com1", "Kaycee shared her kitchen remodel", "Submit it here!"),
            ("apartmenttherapy.com1", "What's Inside by OKIDO", "Enter for a chance to win"),
            ("cntraveler.com1", "shopping guide to Marrakech", "Share this article"),
            ("reuters.com1", "Bombay Stock Exchange", "The best and worst of Bollywood"),
            ("backstage.com1", "Coney Island", "Share:"),
            ("wnet.org2", "INTERACTIVE & TECHNOLOGY COMMITTEE", "Share this:"),
        ]
        for name, included, excluded in cases:
            with self.subTest(name=name):
                html = (DATA / "html" / f"{name}.html").read_bytes()
                body = parse("rust", html, language="en").text
                self.assertIn(included, body)
                self.assertNotIn(excluded, body)

    def test_embedded_stories_in_empty_shells(self):
        for name, first, last in (
            ("pixable.com1", "Bad news for ladies", "Enjoy your week."),
            ("pixable.com2", "It’s hard to believe", "as the originals."),
        ):
            with self.subTest(name=name):
                html = (DATA / "html" / f"{name}.html").read_bytes()
                body = parse("rust", html, language="en").text
                self.assertTrue(body.startswith(first))
                self.assertIn("\n\n", body)
                self.assertTrue(body.endswith(last))

    def test_http_error_fixtures_trigger_retry(self):
        for name in ("details.com1", "fool.com2"):
            html = (DATA / "html" / f"{name}.html").read_bytes()
            for engine in ENGINES:
                with self.subTest(name=name, engine=engine):
                    self.assertEqual(parse(engine, html, language="en").text, "")

    def test_saved_story_titles_and_boundaries(self):
        for html_name, text_name, url, language, title in SAVED_CASES:
            html, expected = read_fixture(html_name, text_name)
            reference = paragraphs(expected)
            for engine in ENGINES:
                with self.subTest(fixture=html_name, engine=engine):
                    article = parse(engine, html, url, language)
                    self.assertEqual(article.title, title)
                    if engine == "python" or html_name == "upworthy.com1":
                        self.assertEqual(article.text, expected)
                    actual = paragraphs(article.text)
                    self.assertEqual(actual[-1:], reference[-1:], "closing paragraph")
                    # The Spanish reference includes a photo caption before
                    # the first paragraph in the article's body.
                    start = 1 if engine == "rust" and html_name == "spanish_article" else 0
                    self.assertEqual(actual[0], reference[start], "opening paragraph")

    def test_explicit_language_and_retry_with_html_language(self):
        html = (
            '<html lang="es"><title>Idiomas</title>'
            f"<div><p>{SPANISH[0]}</p><p>{SPANISH[1]}</p></div></html>"
        )
        mislabeled = html.replace('lang="es"', 'lang="en"')
        for engine in ENGINES:
            with self.subTest(engine=engine):
                # The caller retries with automatic language when the explicit parse is empty.
                self.assertEqual(parse(engine, html, language="en").text, "")
                detected = parse(engine, html)
                self.assertEqual(detected.meta_lang, "es")
                self.assertEqual(paragraphs(detected.text), list(SPANISH))
                explicit = parse(engine, mislabeled, language="es")
                self.assertEqual(explicit.meta_lang, "en")
                for tag in ('<meta name="Language" content="ES">', '<meta http-equiv="Content-Language" content="es-MX">'):
                    tagged = parse(engine, html.replace('<html lang="es">', '<html>' + tag))
                    self.assertEqual(tagged.meta_lang, "es")
                    self.assertEqual(paragraphs(tagged.text), list(SPANISH))
                self.assertEqual(paragraphs(explicit.text), list(SPANISH))

    def test_missing_and_unsupported_html_language_fall_back_to_english(self):
        for attribute in ("", ' lang="zz-ZZ"'):
            html = f"<html{attribute}><div><p>{ENGLISH[0]}</p><p>{ENGLISH[1]}</p></div></html>"
            for engine in ENGINES:
                with self.subTest(language_attribute=attribute, engine=engine):
                    article = parse(engine, html)
                    self.assertEqual(article.meta_lang, "")
                    self.assertEqual(paragraphs(article.text), list(ENGLISH))

    def test_malformed_html_keeps_paragraph_boundaries(self):
        html = (
            '<html lang="en"><head><title>Repair example</title></head><body>'
            f"<article><p>{ENGLISH[0]}<p>{ENGLISH[1]}"
        )
        for engine in ENGINES:
            with self.subTest(engine=engine):
                article = parse(engine, html)
                self.assertEqual(article.title, "Repair example")
                self.assertEqual(paragraphs(article.text), list(ENGLISH))
                self.assertIsNone(article.publish_date)

    def test_empty_extraction_is_a_retry_signal(self):
        html = "<html><head><title>Empty example</title></head><body></body></html>"
        for engine in ENGINES:
            with self.subTest(engine=engine):
                article = parse(engine, html)
                self.assertTrue(article.is_parsed)
                self.assertEqual(article.title, "Empty example")
                self.assertEqual(article.text, "")
                self.assertIsNone(article.publish_date)

    def test_final_publication_date_precedence_and_offset(self):
        for url, higher_priority, expected_date in (
            (EXAMPLE_URL, "2024-03-01T15:00:00-04:00", "2024-03-01T15:00:00-04:00"),
            (EXAMPLE_URL, "invalid", "2024-02-29T00:30:00+05:45"),
            ("https://example.org/2021/04/02/news", "invalid", "2021-04-02T00:00:00"),
        ):
            # Put the lower-priority property first in document order.
            html = (
                "<html><title>Publication date</title>"
                '<meta property="article:published_time" content="2024-02-29T00:30:00+05:45">'
                f'<meta property="rnews:datePublished" content="{higher_priority}">'
                '<meta property="og:published_time" content="2020-01-01T00:00:00Z">'
                "</html>"
            )
            for engine in ENGINES:
                with self.subTest(url=url, higher_priority=higher_priority, engine=engine):
                    article = parse(engine, html, url)
                    self.assertEqual(publication_date(article), expected_date)
                    # The consumer formats the original local calendar date.
                    self.assertEqual(article.publish_date.strftime("%Y/%m/%d"),
                                     expected_date[:10].replace("-", "/"))


if __name__ == "__main__":
    if sys.argv[1:] == ["--report"]:
        report()
    else:
        unittest.main()
