"""Exercise the optional extension without a scraper, network or browser."""
import json
import unittest

import emalpha_newspaper as native


class OfflineRecovery(unittest.TestCase):
    page = "https://publisher.example/news/exports/"
    link = "https://publisher.example/wp-json/wp/v2/posts/24"
    head = f'<link rel="alternate" type="application/json" href="{link}">'
    paragraph = "The ministry said that exports of machinery increased during the first quarter."

    def test_discovery_and_cached_response(self):
        fields, links = native.inspect_article(self.head, self.page, "en")
        self.assertEqual(fields[1], "")
        self.assertEqual(links, [self.link])
        payload = json.dumps({
            "id": 24, "type": "post", "status": "publish",
            "slug": "exports", "link": self.page,
            "date": "2026-04-12T09:30:00+02:00",
            "title": {"rendered": "Exports rise"},
            "content": {"protected": False, "rendered": f"<p>{self.paragraph}</p>"},
        })
        result = native.parse_cached_article(self.head, self.page, "en", self.link, payload)
        self.assertEqual(result[:3], ("Exports rise", self.paragraph, "2026-04-12T09:30:00+02:00"))
        self.assertEqual(native.parse_article_response(payload, self.page, "en"), result)
        self.assertIsNone(native.parse_article_response(payload, self.page + "other", "en"))
        self.assertEqual(native.parse_cached_article(
            self.head, self.page, "en", self.link + "0", payload), fields)

    def test_existing_content_wins(self):
        html = self.head + f"<article><p>{self.paragraph}</p></article>"
        result, links = native.inspect_article(html, self.page, "en")
        self.assertEqual(links, [])
        self.assertEqual(result[1], self.paragraph)
        self.assertEqual(result, native.parse_article_with_metadata(html, self.page, "en"))
