use emalpha_newspaper::parse;

const LEAD: &str = "The regional transport authority has approved funding for new bus routes from the city to the airport.";
const BODY: &str = "The first buses will leave from the northern station next Tuesday after an inspection of the new lanes.";
const TITLE: &str = "New airport bus routes approved";

#[test]
fn a_declared_sponsored_slot_is_separate_from_the_report() {
    let pitch =
        "Passengers should act immediately to obtain discounts on their next visit to the airport.";
    let slot = format!(
        r#"<div role="complementary" data-adserver-slot="bottom">
        <div class="ad"><p>{pitch}</p><p><a href="/offers" rel="nofollow sponsored">Save today</a></p></div></div>"#
    );
    for panel in [
        slot.clone(),
        slot.replace("bottom", "rail")
            .replace("sponsored", "SPONSORED")
            .replace("class=\"ad\"", ""),
    ] {
        let story = format!(
            r#"<article><h1>{TITLE}</h1><div class="article-text" data-adserver-inline>
            <p>{LEAD}</p>{panel}<p>{BODY}</p></div></article>"#
        );
        assert_eq!(parse(&story, "en").text, format!("{LEAD}\n\n{BODY}"));
        assert!(parse(&panel, "en").text.is_empty());
    }
}

#[test]
fn a_sponsor_reference_or_layout_setting_cannot_delete_reporting() {
    for attrs in [
        "class='ad-slot' data-adserver-inline",
        "class='ad' role='complementary'",
        "class='ads' data-adserver-slot='left'",
        "class='advertisement' data-adserver-inline data-adserver-source='wire'",
    ] {
        let story = format!(
            r#"<article><h1>{TITLE}</h1><div {attrs}>
            <p>{LEAD}</p><a rel="sponsored" href="/source">Source</a><p>{BODY}</p></div></article>"#
        );
        let text = parse(&story, "en").text;
        assert!(text.contains(LEAD) && text.contains(BODY), "{attrs}");
    }
    let story = format!("<main><div role='complementary' data-adserver-slot='banner'><article><h1>{TITLE}</h1><p>{LEAD}</p><p>{BODY}</p><a href='/source' rel='sponsored'>Sponsor</a></article></div></main>");
    assert!(parse(&story, "en").text.contains(BODY));
}

#[test]
fn ordinary_visible_body_needs_no_layout_or_metadata_exception() {
    let story =
        format!("<h1>{TITLE}</h1><div class='article-body'><p>{LEAD}</p><p>{BODY}</p></div>");
    for attr in [
        "class='min-[1200px]:w-[calc(100%-var(--padding))]'",
        "class='min-[1200px]:w-[calc(100%-var(--rail-ads-width))]'",
        "class='container vertical-ad-con'",
        "class='container horizontal-ad-container'",
        "id='ad_portal' class='main'",
        "id='column-ad-top-bot' class='document_content'",
        "class='advertisement'",
    ] {
        let html = format!("<main><div {attr}>{story}</div></main>");
        assert_eq!(
            parse(&html, "en").text,
            format!("{LEAD}\n\n{BODY}"),
            "{attr}"
        );
        let organization = format!(
            r#"<script type="application/ld+json">{{"@type":"Organization","name":"News"}}</script>{html}"#
        );
        assert_eq!(
            parse(&organization, "en").text,
            format!("{LEAD}\n\n{BODY}"),
            "{attr}"
        );
        for flag in ["data-paid='true'", "data-ad-slot='right'", "hidden"] {
            let blocked = html.replace(attr, &format!("{attr} {flag}"));
            assert!(parse(&blocked, "en").text.is_empty(), "{attr} {flag}");
        }
    }
}

#[test]
fn visible_copy_in_an_editorial_container_survives_a_layout_label() {
    for shell in [
        "<main><div class='article paywall'><h1>News</h1>STORY</div></main>",
        "<section><h1>News</h1><div><div class='paywall'>STORY</div></div></section>",
        "<article><h1>News</h1><div class='paywall'>STORY</div></article>",
        "<main><div class='paywall column'><article><h1>News</h1>STORY</article></div></main>",
        "<form method='post'><input type='hidden' name='__VIEWSTATE'><article><h1>News</h1>STORY</article></form>",
    ] {
        let page = shell.replace("STORY",&format!("<p>{LEAD}</p><p>{BODY}</p>"));
        assert_eq!(parse(&page,"en").text,format!("{LEAD}\n\n{BODY}"),"{shell}");
        for attr in ["data-paid='true'", "data-access='private'", "hidden"] {
            let preview = page.replace(&format!("<p>{BODY}"),&format!("<p {attr}>{BODY}"));
            let text = parse(&preview, "en").text;
            assert_eq!(text, LEAD, "{shell} {attr}");
        }
    }
}

#[test]
fn print_only_rights_notice_never_ends_a_retry() {
    let notice = "Copyright © The Gazette. All rights reserved. Reproduction or redistribution of this material is prohibited without written permission from the publisher.";
    let page = format!(
        "<main><div class='wide'><p class='mx-auto hidden print:block'>{notice}</p></div></main>"
    );
    assert!(parse(&page, "en").text.is_empty());
    for class in [
        "print:block",
        "hidden md:block print:block",
        "hidden lg:flex print:block",
    ] {
        assert_eq!(
            parse(&page.replace("mx-auto hidden print:block", class), "en").text,
            notice
        );
    }
    let page = format!("<article><p>{LEAD}</p><p class='hidden print:block'>{BODY}</p></article>");
    assert_eq!(parse(&page, "en").text, format!("{LEAD}\n\n{BODY}"));
}

#[test]
fn a_download_banner_does_not_become_the_story() {
    let offer = "Discover the latest movies and television shows available in your region today.";
    let banner = format!("<div class='banner-info'><div class='banner-logo'><img alt='app' src='app.png'></div><div class='banner-description'><span>Watch now</span><span>{offer}</span></div></div><a class='button banner-download-link' href='/get'>Explore the app</a>");
    for label in ["banner-ads", "stage", "ads"] {
        let block = format!("<div class='{label}'>{banner}</div>");
        assert!(parse(&block, "en").text.is_empty());
        let story = format!("<article><p>{LEAD}</p>{block}<p>{BODY}</p></article>");
        assert_eq!(parse(&story, "en").text, format!("{LEAD}\n\n{BODY}"));
        let enclosing = format!(
            "<div class='{label}'>{banner}<article><p>{LEAD}</p><p>{BODY}</p></article></div>"
        );
        assert!(parse(&enclosing, "en").text.contains(BODY));
    }
}

#[test]
fn a_visible_deck_belongs_to_the_selected_report_even_when_metadata_is_an_excerpt() {
    let deck = "The first passengers on the new routes will pay less than three dollars per trip, excluding a luggage fee.";
    let page = format!("<title>{TITLE}</title><meta property='og:description' content='The regional transport authority has published new fares.'><main><header><h1>{TITLE}</h1><p class='article-subtitle'>{deck}</p></header><div><article><p>{LEAD}</p><p>{BODY}</p></article></div></main>");
    let parsed = parse(&page, "en").text;
    assert_eq!(parsed, format!("{deck}\n\n{LEAD}\n\n{BODY}"));
    let exact = page
        .replace(
            "The regional transport authority has published new fares.",
            deck,
        )
        .replace(
            "</main>",
            "<aside><article><a href='/next'>Next story</a></article></aside></main>",
        );
    assert_eq!(parse(&exact, "en").text, parsed);
    for attr in [
        "hidden",
        "data-access='paid'",
        "data-ad-slot='footer'",
        "aria-hidden='true'",
        "data-private='true'",
    ] {
        let blocked = page.replace("<p class", &format!("<p {attr} class"));
        let parsed = parse(&blocked, "en").text;
        assert!(!parsed.contains(deck), "{attr} {parsed}");
        assert!(parsed.contains(BODY));
    }
    let other = page
        .replace("<header>", "<aside><header>")
        .replace("</header>", "</header></aside>");
    assert!(!parse(&other, "en").text.contains(deck));
    for other in [
        page.replace("<header>", "<header data-status='draft'>"),
        page.replace("<main>", "<main><article><p>A different story about a quarterly earnings report by another company in the sector.</p></article>"),
        page.replace(&format!("<h1>{TITLE}"), "<h1>Other local news in pictures"),
        page.replace("<article>", "<article data-article-id='another-story'>"),
    ] {
        assert!(!parse(&other,"en").text.contains(deck),"{other}");
    }
}

#[test]
fn nested_publishing_signals_apply_with_or_without_layout_labels() {
    for outer in ["show_ads", "ads", "panel", "ad-column-layout"] {
        for attr in [
            "class=related",
            "data-access='paid'",
            "data-private='true'",
            "data-status='draft'",
            "data-status='deleted'",
            "data-status='Private'",
            "data-private='true' data-status='published'",
            "data-status='published' data-private='true'",
            "data-sponsored='true'",
            "data-ad-slot='7'",
        ] {
            let page = format!("<main><article {attr}><div class='{outer}'><p>{LEAD}</p><p>{BODY}</p></div></article></main>");
            assert!(parse(&page, "en").text.is_empty(), "{outer} {attr}");
        }
        let page = format!("<div class='{outer}'><article data-private='false' data-sponsored='0'><p>{LEAD}</p><p data-status='draft'>The draft budget was withdrawn from consideration by the finance committee.</p><p>{BODY}</p></article></div>");
        assert_eq!(parse(&page, "en").text, format!("{LEAD}\n\n{BODY}"));
    }
}
