use emalpha_newspaper::article_links::discover;

const PAGE: &str = "https://publisher.example/news/election-results/";
const LINK: &str = r#"<link rel="alternate" title="JSON" type="application/json" href="/Blog/wp-json/wp/v2/posts/192">"#;

#[test]
fn explicit_alternate_deduplicates_and_excludes_oembed() {
    let html = format!(
        r#"<head><link rel="alternate" title="oEmbed (JSON)" type="application/json+oembed" href="/wp-json/oembed/1.0/embed?url=example">
    {LINK}<link rel="ALTERNATE" type="application/JSON; charset=utf-8" href="https://PUBLISHER.example:443/Blog/wp-json/wp/v2/posts/192"></head>"#
    );
    assert_eq!(
        discover(&html, PAGE),
        ["https://publisher.example/Blog/wp-json/wp/v2/posts/192"]
    );
}

#[test]
fn generic_endpoint_requires_matching_story_and_type() {
    let link =
        r#"<link rel="alternate" type="application/json" href="/api/articles/election-results">"#;
    let html = format!(r#"<meta property="og:type" content="article">{link}"#);
    assert_eq!(
        discover(&html, PAGE),
        ["https://publisher.example/api/articles/election-results"]
    );
    assert!(discover(link, PAGE).is_empty());
    for path in [
        "/api/articles/other",
        "/api/comments/election-results",
        "/feed.json",
        "/api/articles/election-results?token=abc",
    ] {
        assert!(discover(&html.replace("/api/articles/election-results", path), PAGE).is_empty());
    }
}

#[test]
fn reject_unrelated_or_unsafe_targets() {
    for href in [
        "//other.example/wp-json/wp/v2/posts/1",
        "https://publisher.example@evil.example/wp-json/wp/v2/posts/1",
        "https://user@publisher.example/wp-json/wp/v2/posts/1",
        "https://publisher.example:8080/wp-json/wp/v2/posts/1",
        "/wp-json/wp/v2/posts/0",
        "/wp-json/wp/v2/posts",
        "/wp-json/wp/v2/users/7",
        "/wp-json/wp/v2/posts/23?context=edit",
        "/wp-json/wp/v2/posts/23#x",
        "/a%2fb/wp-json/wp/v2/posts/1",
        "http://publisher.example/wp-json/wp/v2/posts/1",
    ] {
        assert!(
            discover(&LINK.replace("/Blog/wp-json/wp/v2/posts/192", href), PAGE).is_empty(),
            "{href}"
        );
    }
    for page in [
        "http://publisher.example/article",
        "https://127.0.0.1/a",
        "https://[::1]/a",
        "https://localhost/a",
        "https://internal.local/a",
    ] {
        assert!(discover(LINK, page).is_empty());
    }
}

#[test]
fn reject_conflicts_inert_markup_and_restrictions() {
    for html in [
        format!("{LINK}{}", LINK.replace("192", "193")),
        format!("<template>{LINK}</template>"),
        format!("<base href='https://other.example/'>{LINK}"),
        format!("<body>{LINK}</body>"),
        format!("<link rel='canonical' href='/other'>{LINK}"),
        format!("<meta property='og:type' content='website'>{LINK}"),
        format!("{LINK}<div data-access='locked'></div>"),
        format!(
            "{LINK}<script type='application/ld+json'>{{\"isAccessibleForFree\":false}}</script>"
        ),
        LINK.replace("alternate", "preload"),
        LINK.replace("application/json", "application/json+oembed"),
    ] {
        assert!(discover(&html, PAGE).is_empty(), "{html}");
    }
}

#[test]
fn do_not_offer_alternates_for_subscriber_or_draft_pages() {
    for gate in [
        "<h3>PROTECTED CONTENT</h3><form><input type=password></form>",
        "<div data-testid='doc-draft'><p aria-hidden='true'>Draft.</p></div>",
    ] {
        let html = format!("{LINK}{gate}");
        assert!(discover(&html, PAGE).is_empty());
    }
}
