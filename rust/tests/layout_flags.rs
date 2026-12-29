use emalpha_newspaper::parse;

const FIRST: &str = "All the stations on the southern route will reopen on Saturday after the repairs to the main railway line.";
const LAST: &str = "Passengers on the northern route will need to take a replacement bus until the end of the month.";

#[test]
fn responsive_width_can_account_for_an_ad_on_free_pages() {
    let page = format!(
        r#"<script type="application/ld+json">{{"@type":"NewsArticle","isAccessibleForFree":true}}</script>
    <div class="min-[1200px]:w-[calc(100%-var(--rail-ads-width))]">
      <h1>New timetable</h1><p>{FIRST}</p><p>{LAST}</p>
    </div>"#
    );
    assert_eq!(parse(&page, "en").text, format!("{FIRST}\n\n{LAST}"));
    assert_eq!(
        parse(&page.replace("min-", "ad-"), "en").text,
        format!("{FIRST}\n\n{LAST}")
    );
    for visible in [
        page.replace("isAccessibleForFree", "enabled"),
        page.replace("<h1>", "<h2>"),
    ] {
        assert!(parse(&visible, "en")
            .text
            .ends_with(&format!("{FIRST}\n\n{LAST}")));
    }
    for blocked in [
        page.replace("true", "false"),
        page.replace("NewsArticle", "Product"),
        page.replace("min-", "promo min-"),
        page.replace("<div ", "<div data-ad-slot='rail' "),
        page.replace("<div ", "<div hidden "),
    ] {
        assert_eq!(parse(&blocked, "en").text, "");
    }
}

#[test]
fn layout_flags_describe_widgets_beside_a_story() {
    for (classes, tag) in [
        ("has-ad-left has-ad-right", "main"),
        ("post type-post no-share share-simple", "section"),
        ("page-header-A-footer", "article"),
    ] {
        let page = format!(
            r#"<script type="application/ld+json">{{"@type":"NewsArticle","isAccessibleForFree":true}}</script><div class="{classes}"><{tag}><h1>New timetable</h1><p>{FIRST}</p><p>{LAST}</p></{tag}></div>"#
        );
        assert_eq!(parse(&page, "en").text, format!("{FIRST}\n\n{LAST}"));
        let subheading = page.replace("<h1>", "<h2>");
        let body = parse(&subheading, "en").text;
        if classes.starts_with("has-ad") {
            assert!(body.ends_with(&format!("{FIRST}\n\n{LAST}")));
        } else {
            assert!(body.is_empty());
        }
        for blocked in [
            page.replace("<h1>", "<h2>")
                .replace("<div ", "<div data-ad-slot='rail' "),
            page.replace(classes, &format!("promo {classes}")),
        ] {
            assert_eq!(parse(&blocked, "en").text, "");
        }
    }
}
#[test]
fn wrappers_cannot_restore_a_restricted_preview() {
    let page = format!(
        r#"<script type="application/ld+json">{{"@type":"NewsArticle","isAccessibleForFree":false}}</script>
    <div class="page-header-A-footer"><article><h1>New timetable</h1><p>{FIRST}</p><p>{LAST}</p></article></div>"#
    );
    assert_eq!(parse(&page, "en").text, "");
    assert_eq!(
        parse(&page.replace("false", "true"), "en").text,
        format!("{FIRST}\n\n{LAST}")
    );
}

#[test]
fn explicit_and_unmarked_prose_inside_a_story() {
    let page = format!(
        r#"<main><article><div class="single-news-text-ad"><div itemprop="articleBody"><p>{FIRST}</p><p>{LAST}</p></div></div></article></main>"#
    );
    assert_eq!(parse(&page, "en").text, format!("{FIRST}\n\n{LAST}"));
    for visible in [
        page.replace("articleBody", "description"),
        page.replace("article>", "section>"),
    ] {
        assert_eq!(parse(&visible, "en").text, format!("{FIRST}\n\n{LAST}"));
    }
    for blocked in [
        page.replace("<div class", "<div data-ad-slot='body' class"),
        page.replace("text-ad", "text-ad promo"),
    ] {
        assert_eq!(parse(&blocked, "en").text, "");
    }
}
