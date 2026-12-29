use emalpha_newspaper::parse_with_url;

const TITLE: &str = "City approves grants for flood repairs";
const URL: &str = "https://city.example/grants";
const INTRO: &str = "The city council voted on Thursday to cover a quarter of the cost of repairs to homes in the valley after the river flooded in May.";
const BACKGROUND: &str = "The decision followed two months of negotiations with the owners of the properties that had been damaged by the rising water.";
const FACT: &str = "Officials have approved 38 applications for emergency repairs so far.";
const LIMIT: &str = "The fund will not cover vacant buildings or holiday homes.";
const ASIDE: &str = "<aside><div class='related'><h3>Other news</h3><a href='/hockey'>Final score</a><p>The hockey team will travel to the north for a league game on Monday.</p></div></aside>";

fn report(tag: &str, gap: &str) -> String {
    let linked = FACT.replace("38 applications", "<a href='/register'>38 applications</a>");
    format!(
        "<main><article><h1>{TITLE}</h1>\
         <{tag}><p>{INTRO}</p><p>{BACKGROUND}</p></{tag}>\
         {gap}<{tag}><p>{linked}</p><p>{LIMIT}</p></{tag}></article></main>"
    )
}

fn page(tag: &str, gap: &str) -> String {
    format!(
        "<title>{TITLE}</title><meta property='og:title' content='{TITLE}'>\
         <meta property='og:type' content='article'><link rel='canonical' href='{URL}'>{}",
        report(tag, gap)
    )
}

fn text(html: &str) -> String {
    parse_with_url(html, URL, "en").text
}

#[test]
fn keep_the_quantity_and_exception_across_anonymous_sections() {
    for tag in ["div", "section"] {
        for gap in ["", ASIDE] {
            assert_eq!(
                text(&page(tag, gap)),
                [INTRO, BACKGROUND, FACT, LIMIT].join("\n\n"),
                "{tag} {gap}"
            );
        }
    }
}

#[test]
fn a_unique_headline_and_page_title_can_identify_both_halves_without_social_metadata() {
    let title = format!("<title>{TITLE} | City Press</title>");
    let ad = "<div class='advertisement'><span>Advertising</span></div>";
    let parts = report("div", ad).replace("<div>", "<div class=content>");
    for body in [report("section", ASIDE), parts.clone()] {
        assert_eq!(
            text(&format!("{title}{body}")),
            [INTRO, BACKGROUND, FACT, LIMIT].join("\n\n")
        );
    }
    for changed in [
        parts.replace("class='advertisement'", ""),
        parts.replace("<span>Advertising</span>", "<h2>Other news</h2>"),
        parts.replacen("<div class=content>", "<div>", 1),
        parts.replace(ad, &format!("{ad}{ad}")),
    ] {
        assert_eq!(
            text(&format!("{title}{changed}")),
            [INTRO, BACKGROUND].join("\n\n"),
            "{changed}"
        );
    }
}

#[test]
fn a_matching_title_cannot_override_conflicting_declarations_or_access() {
    let html = format!(
        "<title>{TITLE} | City Press</title>{}",
        report("section", ASIDE)
    );
    for changed in [
        html.replace("<h1>", "<h1 hidden>"),
        format!("{html}<h1>{TITLE}</h1>"),
        html.replace("<h1>", "<h1>New "),
        html.replace(" | City Press", " approved | City Press"),
        html.replace("<main>", "<title>Other page</title><main>"),
        html.replace("<main>", "<meta name='OG:Title' content='Earlier report'><main>"),
        html.replace("<main>", "<meta property='og:type' content='website'><main>"),
        html.replace("<main>", "<meta name='access' content='private'><main>"),
        html.replace("<main>", r#"<script>{"isLocked":true}</script><main>"#),
        html.replace("<main>", "<link rel='canonical' href='/other'><main>"),
        html.replace("<main>", &format!("<meta name='og:title' content='{TITLE}'><meta property='og:title' content='Other'><main>")),
    ] {
        assert_eq!(text(&changed), [INTRO, BACKGROUND].join("\n\n"), "{changed}");
    }
}

#[test]
fn a_separate_or_withheld_panel_cannot_supply_the_ending() {
    let original = page("div", ASIDE);
    for attr in [
        "id='other'",
        "data-story-url='/other'",
        "data-article-id='new'",
        "itemprop='comment'",
        "data-reply-id='73'",
        "role='navigation'",
        "data-author='Lee'",
        "hidden",
        "data-paid='true'",
        "data-ad-slot='inline'",
        "class='advertisement'",
    ] {
        let changed = original.replace("</aside><div>", &format!("</aside><div {attr}>"));
        assert_eq!(text(&changed), [INTRO, BACKGROUND].join("\n\n"), "{attr}");
    }
}

#[test]
fn require_the_same_page_and_two_plain_prose_groups() {
    let html = page("section", "");
    for changed in [
        html.replace("<title>", "<meta name='access' content='paid'><title>"),
        html.replace("<title>", r#"<script>{"isLocked":true}</script><title>"#),
        html.replace("<title>", "<title>Earlier coverage of "),
        html.replace("<h1>", "<h1>New headline for "),
        html.replace(URL, "https://city.example/elsewhere"),
        html.replace("<p>Officials", "<h2>Another story</h2><p>Officials"),
        html.replace("</section><section>", "</section>Other news<section>"),
        html.replace("href='/register'", "href='/register' rel='sponsored'"),
        html.replace(
            "38 applications",
            "<span data-private='true'>38 applications</span>",
        ),
        html.replace(LIMIT, BACKGROUND),
        html.replace(LIMIT, "Subscribe to our weekly newsletter."),
        page("section", "<div>Advertisement</div>"),
    ] {
        assert_eq!(
            text(&changed),
            [INTRO, BACKGROUND].join("\n\n"),
            "{changed}"
        );
    }
}

#[test]
fn identical_visible_columns_do_not_depend_on_one_css_name() {
    for class in [
        "copy",
        "grid-8 article-copy",
        "column-3c12",
        "texto",
        "ニュース本文",
    ] {
        for gap in [
            ASIDE,
            "<div data-ad-slot='inline'><span>Sponsored</span></div>",
        ] {
            let html =
                page("section", gap).replace("<section>", &format!("<section class='{class}'>"));
            assert_eq!(
                text(&html),
                [INTRO, BACKGROUND, FACT, LIMIT].join("\n\n"),
                "{class} {gap}"
            );
        }
    }
}

#[test]
fn page_chrome_cannot_identify_matching_but_independent_columns() {
    let html = page("section", ASIDE);
    for field in [
        "data-story-id='another'",
        "data-private='true'",
        "itemprop='comment'",
        "data-ad-slot='banner'",
    ] {
        let other = html.replace("<section>", &format!("<section class='copy' {field}>"));
        assert!(!text(&other).contains(LIMIT), "{field}");
    }
}

const CORRECTION: &str =
    "A correction on Friday reduced the number of approved applications to 31.";

fn marked_page(class: &str, wrapped: bool, reverse: bool) -> String {
    let correction = CORRECTION.replace("Friday ", "Friday </span><span>");
    let facts = format!(
        "<section class='{class}' itemprop='articleBody'><div><p>{FACT}</p></div>\
         <p>{LIMIT}</p><p><span>{correction}</span></p></section>"
    );
    let context = format!(
        "<section class='copy' itemprop='articleBody'><div class='details'>\
         <p>{INTRO}</p><p>{BACKGROUND}</p></div></section>"
    );
    let mut parts = [facts, context];
    if reverse {
        parts.reverse();
    }
    if wrapped {
        parts = parts.map(|part| format!("<div>{part}</div>"));
    }
    format!(
        "<title>{TITLE}</title><meta property='og:title' content='{TITLE}'>\
         <meta property='og:type' content='article'><meta property='og:url' content='{URL}'>\
         <link rel='canonical' href='{URL}'><main><article><h1>{TITLE}</h1>{}{}</article></main>",
        parts[0], parts[1]
    )
}

#[test]
fn repeated_body_sections_keep_the_correction_in_document_order() {
    for (class, wrapped) in [("copy", true), ("opening", true), ("copy top", false)] {
        for (reverse, expected) in [
            (false, [FACT, LIMIT, CORRECTION, INTRO, BACKGROUND]),
            (true, [INTRO, BACKGROUND, FACT, LIMIT, CORRECTION]),
        ] {
            let html = marked_page(class, wrapped, reverse);
            assert_eq!(text(&html), expected.join("\n\n"), "{html}");
        }
    }
}

#[test]
fn matching_unmarked_columns_keep_the_revised_figure() {
    let html = format!(
        "<title>{TITLE}</title><article><h1>{TITLE}</h1>\
         <section class='content-widget'><p>{INTRO}</p><p>{BACKGROUND}</p><p>{FACT}</p></section>\
         <section class='content-widget'><p>{CORRECTION}</p><p>{LIMIT}</p></section></article>"
    );
    assert_eq!(
        text(&html),
        [INTRO, BACKGROUND, FACT, CORRECTION, LIMIT].join("\n\n")
    );
}

#[test]
fn never_bridge_an_intervening_correction_or_a_second_story() {
    let html = marked_page("opening", true, false);
    for gap in [
        "<aside><p>Correction: Only 26 grants were approved.</p></aside>",
        "<aside data-story-url='/other'><h2>Metro Energy raises dividend</h2></aside>",
        "<div class='advertisement'><span>Correction: Only 26 grants were approved.</span></div>",
    ] {
        let changed = html.replace(
            "</section></div><div>",
            &format!("</section></div>{gap}<div>"),
        );
        assert_eq!(text(&changed), [INTRO, BACKGROUND].join("\n\n"), "{gap}");
    }
}

#[test]
fn a_second_body_can_be_an_earlier_version_or_an_independent_post() {
    let page = marked_page("opening", true, false);
    let expected = [INTRO, BACKGROUND].join("\n\n");
    for class in [
        "next-article",
        "nextArticle",
        "article-detail",
        "reader-reply",
        "readerReply",
        "previous-version",
        "older-copy",
        "deleted",
        "line-through",
        "retracted",
    ] {
        for html in [
            page.replace("opening", class),
            page.replacen(
                "<div><section",
                &format!("<div class='{class}'><section"),
                1,
            ),
        ] {
            assert_eq!(text(&html), expected, "{class}");
        }
    }
    for (from, to) in [
        ("<main>", "<main><del>"),
        ("<article>", "<article role='comment'>"),
        ("<article>", "<article data-publication-status='retracted'>"),
        ("<main>", "<main><div role='COMMENT'>"),
        (
            "<article>",
            "<article style='text-decoration:line-through'>",
        ),
        ("<title>", "<style>.opening {display:none}</style><title>"),
        (
            "<title>",
            "<style>.opening span {text-decoration-line:line-through}</style><title>",
        ),
    ] {
        assert_eq!(text(&page.replace(from, to)), expected, "{to}");
    }
}

#[test]
fn nested_or_partial_story_declarations_cannot_authorize_extra_copy() {
    let page = marked_page("opening", true, false);
    let declared = |json: &str| format!("<script type='application/ld+json'>{json}</script>{page}");
    for json in [
        r#"{"@type":"NewsArticle","url":"https://city.example/earlier"}"#.to_owned(),
        r#"{"@type":"WebPage","mainEntity":{"@type":["Article","NewsArticle"],"headline":"Earlier decision"}}"#.to_owned(),
        format!(
            r#"{{"@type":"NewsArticle","@id":"https://city.example/earlier","headline":"{TITLE}"}}"#
        ),
        format!(r#"{{"@type":"NewsArticle","url":"{URL}","articleBody":"{INTRO}"}}"#),
        format!(r#"{{"@type":"Article","headline":"{TITLE}","articleBody":["{INTRO}"]}}"#),
        format!(
            r#"{{"@type":"WebPage","mainEntity":{{"@type":"BlogPosting","headline":"{TITLE}","articleBody":"{INTRO}"}}}}"#
        ),
        format!(
            r#"{{"@type":"WebPage","mainEntity":{{"@type":"Article","headline":"{TITLE}","mainEntityOfPage":{{"@id":"https://city.example/earlier"}}}}}}"#
        ),
    ] {
        assert_eq!(
            text(&declared(&json)),
            [INTRO, BACKGROUND].join("\n\n"),
            "{json}"
        );
    }
    for json in [
        format!(r#"{{"@type":"WebPage","@id":"{URL}"}}"#),
        format!(r#"{{"@type":"NewsArticle","@id":"{URL}#article","headline":"{TITLE}"}}"#),
    ] {
        let ordinary = declared(&json);
        assert_eq!(
            text(&format!("<style>.other {{display:none}}</style>{ordinary}")),
            [FACT, LIMIT, CORRECTION, INTRO, BACKGROUND].join("\n\n")
        );
    }
}

#[test]
fn a_body_marker_cannot_override_conflicting_ownership_or_incomplete_figures() {
    let page = marked_page("opening", true, false);
    for (from, to) in [
        ("<article>", "<article data-article-url='/other'>"),
        ("<div><section", "<div data-story-url='/other'><section"),
        ("<div><section", "<div class='related-card'><section"),
        ("<div><section", "<div><p>31, not 38.</p><section"),
        ("<div><section", "<div>Earlier correction<section"),
        ("itemprop='articleBody'", ""),
        ("<section", "<section itemscope"),
        ("<section", "<section data-access='paid'"),
        ("<section", "<section data-post-url='/other'"),
        ("<div><p>", "<div><h2>Other story</h2><p>"),
        ("<div><p>", "<div hidden><p>"),
        ("<span>", "<span aria-hidden='true'>"),
        ("31.", "<del>38</del>31."),
        ("31.", "3<span>1</span>."),
        ("31.", "3<sup>1</sup>."),
        ("<title>", "<meta name='access' content='private'><title>"),
        ("href='", "href='https://other.example/"),
    ] {
        let changed = page.replacen(from, to, 1);
        assert_eq!(text(&changed), [INTRO, BACKGROUND].join("\n\n"), "{to}");
    }
}

#[test]
fn a_layout_name_does_not_disqualify_two_confirmed_body_sections() {
    let expected = [FACT, LIMIT, CORRECTION, INTRO, BACKGROUND].join("\n\n");
    for class in [
        "content-widget",
        "news-sidebar",
        "story-highlights",
        "share-price",
        "widget-container",
        "next-column",
        "print-version",
        "mobile-version",
        "footer-content",
    ] {
        let ordinary = marked_page("opening", true, false);
        for page in [
            marked_page(class, true, false),
            ordinary.replacen(
                "<div><section",
                &format!("<div class='{class}'><section"),
                1,
            ),
        ] {
            assert_eq!(text(&page), expected, "{class}");
        }
    }
}

#[test]
fn a_longer_neighbor_cannot_win_by_lending_its_own_article_marker() {
    let storm = "Coastal districts are under a severe storm warning until Monday after officials reported high winds and falling trees.";
    let power = "The power company said 716 buildings remained without electricity on Friday after the storm damaged equipment.";
    let roads = "Police said several roads will remain closed and residents should avoid the area until the crews finish emergency repairs.";
    let expected = [INTRO, BACKGROUND].join("\n\n");
    for (class, declaration) in [
        ("content-column", "data-story-url='/storms'"),
        (
            "next-article",
            "data-post-url='https://city.example/storms'",
        ),
        ("copy", "data-article-url='/storm'"),
    ] {
        for wrapped in [true, false] {
            let mut html = marked_page(class, wrapped, true)
                .replace(FACT, storm)
                .replace(LIMIT, power)
                .replace(
                    &CORRECTION.replace("Friday ", "Friday </span><span>"),
                    roads,
                );
            let slot = format!("<section class='{class}' itemprop='articleBody'><div><p>{storm}");
            let (before, after) = html.split_once(&slot).unwrap();
            let other = format!(
                "<section class='{class}' itemprop='articleBody' {declaration}><div><p>{storm}"
            );
            html = format!("{before}{other}{after}");
            assert_eq!(text(&html), expected, "{class} {wrapped}");
            let linked = html.replace(
                &other,
                &other.replace(
                    "<div><p>",
                    "<h2><a href='/storms'>Coastal weather alerts</a></h2><div><p>",
                ),
            );
            assert_eq!(text(&linked), expected, "{class} linked {wrapped}");
        }
    }
}
