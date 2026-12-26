"""Run with python -I check_dropin.py PATH_TO_INSTALLED_WHEEL_DIRECTORY."""
import os
from pathlib import Path
import socket
import sys
from unittest.mock import patch


def offline(*args, **kwargs):
    raise AssertionError("Unexpected network access")


def check(installed):
    socket.socket.connect = socket.getaddrinfo = offline
    os.environ.pop("NEWSPAPER_ENGINE", None)
    sys.path.insert(0, str(installed))
    from newspaper import Article, ArticleException
    import newspaper
    assert Path(newspaper.__file__).resolve().is_relative_to(installed)
    url = "https://example.org/news"
    a = Article(url, language="en", fetch_images=False)
    assert getattr(a.config, "parser_engine", None) == "rust", "Rust is not the default"
    from newspaper import emalpha_newspaper as native
    assert Path(native.__file__).resolve().is_relative_to(installed)
    saved = Path(__file__).resolve().parents[1] / "tests/data/html/upworthy.com1.html"
    a.set_html(saved.read_text(encoding="utf-8"))
    with patch.object(native, "parse_article_with_metadata",
                      wraps=native.parse_article_with_metadata) as parse:
        a.parse()
        parse.assert_called_once()
        assert a.title.startswith("What A Service Dog") and a.text and a.is_valid_body()
        assert a.authors and a.canonical_link
        os.environ["NEWSPAPER_ENGINE"] = "python"
        b = Article(url, language="en", fetch_images=False)
        b.set_html(a.html)
        b.parse()
        parse.assert_called_once()
        assert (a.text, a.title, a.authors) == (b.text, b.title, b.authors)
        assert issubclass(ArticleException, Exception)
    print("Bundled Rust parser and Python rollback passed on saved HTML.")


if __name__ == "__main__":
    check(Path(sys.argv[1]).resolve())
