use emalpha_newspaper::parse;
const FIRST:&str="The railway will reopen this autumn after the crews finish replacing the bridge over the river.";
const LAST:&str="The transit authority will announce its revised timetable later this month after a public hearing.";

#[test]
fn layout_labels_require_a_story_inside() {
    for (class, inner) in [
        (
            "article-layout-no-top-ad",
            "<main><div class='article-body-container'>TEXT</div></main>",
        ),
        ("caption text-start", "<div class='article_post'>TEXT</div>"),
        ("c-non-menu", "<main><article>TEXT</article></main>"),
        (
            "category-content-ads",
            "<div class='left-category-content'><h1>News</h1>TEXT</div>",
        ),
        (
            "navigation-restored",
            "<main><article>TEXT</article></main>",
        ),
        (
            "group/header-newsletter",
            "<div><article>TEXT</article></div>",
        ),
    ] {
        let text = format!("<p>{FIRST}</p><p>{LAST}</p>");
        let page = format!(
            "<div class='{class}'>{}</div>",
            inner.replace("TEXT", &text)
        );
        assert_eq!(
            parse(&page, "en").text,
            format!("{FIRST}\n\n{LAST}"),
            "{class}"
        );
        let plain = format!("<div class='{class}'>{text}</div>");
        if matches!(class, "article-layout-no-top-ad" | "category-content-ads") {
            assert_eq!(parse(&plain, "en").text, format!("{FIRST}\n\n{LAST}"));
        } else {
            assert!(parse(&plain, "en").text.is_empty());
        }
        for negative in [
            format!("<div class='{class}' data-ad-slot='top'>{text}</div>"),
            page.replace("class='", "class='promo "),
            page.replace("<p>", "<p hidden>"),
        ] {
            assert_eq!(parse(&negative, "en").text, "", "{class}");
        }
    }
}

#[test]
fn post_and_menu_labels_require_corroboration() {
    let settings = [
        ("<div id='main' class='with-navigation'><main><article>TEXT</article></main></div>", "id='main'"),
        ("<body class='single-post postid-32'><div class='promo-post-content'><article id='post-32' class='status-publish'>TEXT</article></div></body>", "postid-32"),
        ("<div class='nw_breadcrumb'><main class='top_video_section'><h1>Repairs</h1><div class='video_content'>TEXT</div></main></div>", "top_video_section"),
        (r#"<script type="application/ld+json">{"@type":"NewsArticle","isAccessibleForFree":true}</script><main><div class='container--item container--item--promo'><h1>Repairs</h1>TEXT</div></main>"#, "true"),
    ];
    for (shell, required) in settings {
        let page = shell.replace("TEXT", &format!("<p>{FIRST}</p><p>{LAST}</p>"));
        assert_eq!(
            parse(&page, "en").text,
            format!("{FIRST}\n\n{LAST}"),
            "{shell}"
        );
        assert!(parse(&page.replace(required, "other"), "en")
            .text
            .is_empty());
    }
}

#[test]
fn main_wrapper_must_respect_explicit_access_metadata() {
    let page = format!(
        r#"<script type="application/ld+json">{{"@graph":[{{"@type":"Article","isAccessibleForFree":"false"}}]}}</script><div class="with-navigation" id="main"><main><article><p>{FIRST}</p></article></main></div>"#
    );
    assert!(parse(&page, "en").text.is_empty());
    assert_eq!(parse(&page.replace("false", "true"), "en").text, FIRST);
}

#[test]
fn article_portal_requires_free_article_and_free_subsections() {
    let page = format!(
        r#"<script type="application/ld+json">[{{"@type":"NewsArticle","isAccessibleForFree":true,"hasPart":[{{"@type":"WebPageElement","isAccessibleForFree":true}}]}}]</script><div class="main" id="ad_portal"><article><h1>Schedule</h1><div class="textComponent"><p>{FIRST}</p></div><div class="consentModule"><p>{LAST}</p></div></article></div>"#
    );
    assert_eq!(parse(&page, "en").text, FIRST);
    for bad in [
        page.replace("true", "false"),
        page.replace("true}]", "false}]"),
        page.replace("NewsArticle", "CollectionPage"),
    ] {
        assert!(parse(&bad, "en").text.is_empty());
    }
}

#[test]
fn post_in_mislabeled_sidebar_requires_matching_title_and_lead() {
    let page = format!(
        r#"<meta property="og:type" content="article"><meta property="og:title" content="Bridge repairs"><meta property="og:description" content="{FIRST}"><aside><section><h2>Bridge repairs</h2><div class="post-body"><p>{FIRST}</p><p>{LAST}</p><div class='comments'><p>Community comments live here.</p></div></div></section></aside>"#
    );
    assert_eq!(parse(&page, "en").text, format!("{FIRST}\n\n{LAST}"));
    for bad in [
        page.replace("aside>", "aside hidden>"),
        page.replace("<h2>Bridge", "<h2>Road"),
        page.replace("og:description", "other"),
        page.replace("<p>", "<p hidden>"),
    ] {
        assert!(parse(&bad, "en").text.is_empty());
    }
}

#[test]
fn sponsored_article_needs_matching_headline() {
    let page = format!(
        r#"<meta property="og:type" content="SponsoredArticle"><meta property="og:title" content="Bridge repairs"><div class="min-[1200px]:w-[calc(100%-var(--rail-ads-width))]"><article><h1>Bridge repairs</h1><p>{FIRST}</p></article></div>"#
    );
    assert_eq!(parse(&page, "en").text, FIRST);
    for bad in [
        page.replace("<h1>Bridge", "<h1>Road"),
        page.replace("SponsoredArticle", "advertisement"),
    ] {
        assert!(parse(&bad, "en").text.is_empty());
    }
}

#[test]
fn publication_shells_keep_navigation_out_of_the_body() {
    for (shell, region) in [
        (
            "container container-has-navigation",
            "container-publication",
        ),
        ("side-ads-wrap", "type-page-post"),
    ] {
        let page=format!("<main><div class='{shell}'><nav><p>Other publications</p></nav><div class='{region}'><p>{FIRST}</p><p>{LAST}</p></div></div></main>");
        assert_eq!(parse(&page, "en").text, format!("{FIRST}\n\n{LAST}"));
        let other = page.replace(region, "links");
        if shell == "side-ads-wrap" {
            assert_eq!(parse(&other, "en").text, format!("{FIRST}\n\n{LAST}"));
        } else {
            assert!(parse(&other, "en").text.is_empty());
        }
        let links = other.replace(
            "<div class='links'>",
            "<div class='links' role='navigation'>",
        );
        assert!(parse(&links, "en").text.is_empty());
    }
}
