"""Offline public Article behavior beyond the scraper's extraction fields."""
import os
import sys
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))
from newspaper import Article, Config, build_article
from newspaper.outputformatters import OutputFormatter

URL = "https://example.org/news/hello"
SAVED = (ROOT / "tests/data/html/upworthy.com1.html").read_bytes()


def parse(engine, html=SAVED, **options):
    article = Article(URL, parser_engine=engine, **options)
    article.download(input_html=html)
    article.parse()
    return article


class ArticleAPI(unittest.TestCase):
    def setUp(self):
        for name in ("socket.socket.connect", "socket.getaddrinfo",
                     "newspaper.network.get_html", "newspaper.images.fetch_url"):
            guard = patch(name, side_effect=AssertionError("unexpected network access"))
            mock = guard.start()
            self.addCleanup(guard.stop)
            self.addCleanup(mock.assert_not_called)

    def test_explicit_engine_is_local_to_each_article(self):
        for factory in (Article, build_article):
            with self.subTest(factory=factory):
                config = Config()
                config.parser_engine = "python"
                a = factory(URL, config=config, parser_engine="rust", fetch_images=False)
                self.assertEqual(config.parser_engine, "python")
                b = factory(URL, config=config, parser_engine="python", fetch_images=False)
                a.set_html(SAVED)
                with patch.object(a.config.get_parser(), "fromstring",
                                  side_effect=AssertionError("wrong engine")):
                    a.parse()
                self.assertTrue(a.text)
                self.assertEqual(b.config.parser_engine, "python")

    def test_unknown_engine_fails_before_download_but_allows_override(self):
        for invalid in ("", "Rust", "typo"):
            with self.subTest(engine=invalid), patch.dict(os.environ, NEWSPAPER_ENGINE=invalid):
                with self.assertRaisesRegex(ValueError, "parser engine"):
                    Article(URL)
                a = Article(URL, fetch_images=False, parser_engine="python")
                self.assertEqual(a.config.parser_engine, "python")
                a.set_html(SAVED)
                a.config.parser_engine = invalid
                with self.assertRaisesRegex(ValueError, "parser engine"):
                    a.parse()

    def test_legacy_config_keeps_python_unless_overridden(self):
        config = Config()
        del config.parser_engine  # State saved by the pre-adapter fork.
        a = Article(URL, config=config, fetch_images=False)
        a.set_html(SAVED)
        a.parse()
        self.assertTrue(a.text)
        self.assertEqual(a.config.parser_engine, "python")
        b = Article(URL, config=config, parser_engine="rust", fetch_images=False)
        self.assertEqual(b.config.parser_engine, "rust")
        self.assertEqual(a.config.parser_engine, "python")

    def test_late_compatibility_fields_use_the_original_page(self):
        html = ('<link rel="canonical" href="/article"><meta name="author" content="Alice Green">'
                '<article><p>The river will rise above the footbridge.</p><img src="/map.jpg"></article>')
        for engine in ("python", "rust"):
            with self.subTest(engine=engine):
                a = parse(engine, html, fetch_images=False)
                a.url = "https://changed.example/news"
                a.config.MAX_AUTHORS = 0
                a.set_html("<article>A new story</article>")
                self.assertEqual(a.authors, ["Alice Green"])
                self.assertEqual(a.canonical_link, "https://example.org/article")
                self.assertEqual(a.images, {"https://example.org/map.jpg"})

    def test_late_dom_preserves_caller_video_selection(self):
        movie = SimpleNamespace(src="https://media.example/clip")
        for engine in ("python", "rust"):
            with self.subTest(engine=engine):
                a = parse(engine, fetch_images=False)
                a.set_movies([movie])
                self.assertIsNotNone(a.clean_top_node)
                self.assertEqual(a.movies, [movie.src])

    def test_validity_and_metadata_on_saved_html(self):
        old = parse("python", fetch_images=False)
        new = parse("rust", fetch_images=False)
        self.assertTrue(old.is_valid_body())
        self.assertEqual(new.is_valid_body(), old.is_valid_body())
        for field in ("authors", "meta_site_name", "meta_favicon", "meta_description",
                      "meta_data", "canonical_link", "tags", "meta_keywords",
                      "images", "imgs", "top_img", "top_image", "meta_img", "movies"):
            with self.subTest(field=field):
                self.assertEqual(getattr(new, field), getattr(old, field))

    def test_default_image_mode_uses_the_supplied_html(self):
        html = '<meta property="og:image" content="/photo.jpg"><article><p>Sample story.</p></article>'
        article = parse("rust", html)
        self.assertEqual(article.top_image, "https://example.org/photo.jpg")
        self.assertIn(article.top_image, article.images)

    def test_deferred_images_stay_offline_after_config_change(self):
        html = ('<article><p>This is a story about a parade in the streets.</p>'
                '<img src="/parade.jpg"></article>')
        for engine in ("python", "rust"):
            with self.subTest(engine=engine):
                article = parse(engine, html, fetch_images=False)
                article.config.fetch_images = True
                self.assertEqual(article.images, {"https://example.org/parade.jpg"})
                self.assertEqual(article.top_image, "https://example.org/parade.jpg")
                self.assertTrue(article.config.fetch_images)

    def test_deferred_images_preserve_explicit_selections(self):
        html = '<meta property="og:image" content="/photo.jpg">'
        photo = "https://example.org/photo.jpg"
        chosen = "https://example.org/chosen.jpg"
        for engine in ("python", "rust"):
            with self.subTest(engine=engine, setter="set_top_img_no_check"):
                article = parse(engine, html, fetch_images=False)
                article.set_top_img_no_check(chosen)
                self.assertEqual(article.images, {photo})
                self.assertEqual(article.top_img, chosen)
                self.assertEqual(article.top_image, chosen)
            with self.subTest(engine=engine, setter="set_imgs"):
                article = parse(engine, html, fetch_images=False)
                selected = {chosen}
                article.set_imgs(selected)
                self.assertEqual(article.top_image, photo)
                self.assertIs(article.imgs, selected)
                self.assertIs(article.images, selected)

    def test_scraper_fields_never_need_a_second_dom(self):
        article = Article(URL, parser_engine="rust", fetch_images=False)
        article.set_html(SAVED)
        with patch.object(article.config.get_parser(), "fromstring",
                          side_effect=AssertionError("unexpected lxml parse")):
            article.parse()
            self.assertTrue(article.title and article.text)
            self.assertTrue(article.is_parsed)
            self.assertIsNone(article.publish_date)
            self.assertEqual(article.meta_lang, "en")

    def test_broken_bundled_extension_cannot_silently_use_another_version(self):
        import builtins
        original = builtins.__import__

        def broken(name, globals=None, locals=None, fromlist=(), level=0):
            if level and "emalpha_newspaper" in (fromlist or ()):
                raise ImportError("broken bundled extension")
            return original(name, globals, locals, fromlist, level)

        with patch("newspaper.configuration._DEFAULT_ENGINE", "rust"), \
                patch("builtins.__import__", broken):
            with self.assertRaisesRegex(ImportError, "broken bundled extension"):
                parse("rust", fetch_images=False)

    def test_missing_title_preserves_the_callers_title(self):
        article = parse("rust", "<article><p>New text.</p></article>",
                        fetch_images=False, title="Previously known")
        self.assertEqual(article.title, "Previously known")

    def test_html_compatibility_does_not_reextract_body_text(self):
        old = parse("python", fetch_images=False, keep_article_html=True)
        self.assertTrue(old.article_html)
        with patch.object(OutputFormatter, "convert_to_text",
                          side_effect=AssertionError("Python body fallback")):
            new = parse("rust", fetch_images=False, keep_article_html=True)
            self.assertEqual(new.article_html, old.article_html)
            self.assertTrue(new.text)
            self.assertIsNotNone(new.clean_top_node)

    def test_switching_to_python_resets_deferred_attributes(self):
        article = parse("rust", fetch_images=False, keep_article_html=True)
        self.assertTrue(article.text)
        self.assertTrue(article.article_html)
        article.config.parser_engine = "python"
        article.set_html("<title>A well known headline</title>")
        article.parse()
        self.assertEqual(article.title, "A well known headline")
        for field in ("text", "article_html"):
            with self.subTest(field=field):
                self.assertEqual(getattr(article, field), "")
        self.assertEqual(article.authors, [])
        self.assertEqual(article.movies, [])
        self.assertIsNone(article.clean_top_node)

    def test_reparse_invalidates_cached_metadata(self):
        article = parse("rust", fetch_images=False)
        self.assertTrue(article.authors)
        article.set_html('<meta name="description" content="Revised"><p>Revised</p>')
        article.parse()
        self.assertEqual(article.authors, [])
        self.assertEqual(article.meta_description, "Revised")


if __name__ == "__main__":
    unittest.main()
