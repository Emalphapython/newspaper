"""Adapter for the optional EM Alpha Rust extraction wheel."""

import copy
from collections import namedtuple
from datetime import datetime

from .article import ArticleException
from .cleaners import DocumentCleaner
from .outputformatters import OutputFormatter
from .videos.extractors import VideoExtractor


_ParsedInput = namedtuple("_ParsedInput", "html url max_authors")
_METADATA = ("authors", "meta_favicon", "meta_site_name", "meta_description",
             "canonical_link", "tags", "meta_keywords", "meta_data")
_IMAGES = ("imgs", "images", "top_img", "top_image", "meta_img")
_DOM = ("doc", "top_node", "clean_top_node", "movies")
_DEFERRED = _METADATA + _IMAGES + _DOM + ("clean_doc", "link_hash")


def parse_article(article):
    config = article.config
    from . import configuration
    if configuration._DEFAULT_ENGINE == "rust":
        from . import emalpha_newspaper
    else:
        try:
            import emalpha_newspaper
        except ImportError as exc:
            raise ImportError("Install the emalpha-newspaper wheel from ./rust first") from exc

    language = "" if config.use_meta_language else config.language
    try:
        title, text, published, detected = emalpha_newspaper.parse_article_with_metadata(
            article.html, article.url, language
        )
    except UnicodeEncodeError as exc:
        raise ArticleException("Invalid Unicode in Rust extraction input") from exc
    article.set_title(title)
    article.text = text[:config.MAX_TEXT]
    article.publish_date = datetime.fromisoformat(published) if published else None
    article.meta_lang = detected or ""

    # Keep the parsed input, even if set_html() is called before the next parse.
    article._native_input = _ParsedInput(article.html, article.url, config.MAX_AUTHORS)
    for field in _DEFERRED:
        article.__dict__.pop(field, None)
    article.article_html = ""
    if config.keep_article_html:
        _load_dom(article)
    if config.fetch_images:
        article.fetch_images()
    article.is_parsed = True


def load_field(article, name):
    """Materialize only the legacy API group requested by the caller."""
    source = article._native_input
    if name == "clean_doc":
        article.clean_doc = article.config.get_parser().fromstring(source.html)
    elif name == "link_hash":
        from .utils import RawHelper
        article.link_hash = RawHelper.get_parsing_candidate(
            source.url, source.html).link_hash
    elif name in _METADATA:
        doc = article.clean_doc
        extractor = article.extractor
        values = {
            "authors": extractor.get_authors(doc)[:source.max_authors] if doc is not None else [],
            "meta_favicon": extractor.get_favicon(doc) if doc is not None else "",
            "meta_site_name": extractor.get_meta_site_name(doc) if doc is not None else "",
            "meta_description": extractor.get_meta_description(doc) if doc is not None else "",
            "canonical_link": extractor.get_canonical_link(source.url, doc) if doc is not None else "",
            "tags": extractor.extract_tags(doc) if doc is not None else set(),
            "meta_keywords": [k.strip() for k in extractor.get_meta_keywords(doc).split(",")] if doc is not None else [],
            "meta_data": extractor.get_meta_data(doc) if doc is not None else {},
        }
        for key, value in values.items():
            article.__dict__.setdefault(key, value)
    elif name in _IMAGES:
        # Image setters write several aliases. Keep caller selections made
        # after parse() while filling in the rest of the group.
        selected = {key: article.__dict__[key] for key in _IMAGES if key in article.__dict__}
        try:
            if article.clean_doc is None:
                article.set_imgs([])
                article.set_meta_img("")
            else:
                # A shared config may have changed since the offline parse.
                article._extract_images(source.url, allow_network=False)
        finally:
            article.__dict__.update(selected)
    elif name in _DOM:
        _load_dom(article)
    else:
        raise AttributeError(name)
    return article.__dict__[name]


def _load_dom(article):
    """Compatibility DOM for retained HTML, image selection and video queries.

    Text, title, date and language always come from the native parse.
    """
    article.top_node = article.clean_top_node = article.doc = None
    load_movies = "movies" not in article.__dict__
    if load_movies:
        article.movies = []
    if article.clean_doc is None:
        return
    if article.config.use_meta_language:
        article.extractor.update_language(article.meta_lang)
    article.doc = DocumentCleaner(article.config).clean(copy.deepcopy(article.clean_doc))
    node = article.extractor.calculate_best_node(article.doc)
    if node is None:
        return
    if load_movies:
        article.set_movies(VideoExtractor(article.config, node).get_videos())
    article.top_node = article.extractor.post_cleanup(node)
    article.clean_top_node = copy.deepcopy(article.top_node)
    if article.config.keep_article_html:
        formatter = OutputFormatter(article.config)
        formatter.top_node = article.top_node
        formatter.remove_negativescores_nodes()
        article.set_article_html(formatter.convert_to_html())
