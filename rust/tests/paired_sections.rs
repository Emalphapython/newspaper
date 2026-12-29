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
