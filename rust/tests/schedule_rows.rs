use emalpha_newspaper::parse;

const LEAD: &str =
    "The transport authority has published the schedule for all routes across the town";
const REST: &str = "and urged passengers to check the new timetable.";
const CLOSE: &str = "To claim the new vouchers, customers must bring a photo identification card to the municipal office in the city centre.";
const GROUPS: &str =
    "Several groups will be able to claim vouchers for the routes under the new rules:";
const CATEGORY: &str = "Former regional transport authority employees (RTA)";
const CUE: &str = "Here are the dates for the areas under the first part of the scheme:";
const ROWS: [&str; 3] = [
    "Zone 1: Monday 4 January",
    "Zone 2: Tuesday 5 January",
    "Zone 3: Wednesday 6 January",
];

fn spaced() -> String {
    format!(
        "<div><div>{LEAD} {REST}</div><br><br>{GROUPS}<br><br>\
        <div>{CATEGORY}</div><div><br></div>\
        <div>Qualifying residents of the coastal districts and their neighbours</div>\
        <br><br><b>{CUE}</b><br><br><div>{}</div><div><br></div>\
        Zone 4: Thursday 7 January<br><br><b>{CLOSE}</b></div>",
        ROWS.join("</div><div><br></div><div>")
    )
}

#[test]
fn blank_lines_separate_plain_items_after_a_colon() {
    let result = parse(&spaced(), "en").text;
    let indented = spaced().replace("</div><div>", "</div>\n    <div>");
    assert_eq!(parse(&indented, "en").text, result);
    let lines = result.lines().filter(|s| !s.is_empty()).collect::<Vec<_>>();
    assert_eq!(
        lines,
        [
            &format!("{LEAD} {REST}"),
            GROUPS,
            CATEGORY,
            "Qualifying residents of the coastal districts and their neighbours",
            CUE,
            ROWS[0],
            ROWS[1],
            ROWS[2],
            "Zone 4: Thursday 7 January",
            CLOSE
        ]
    );
}

#[test]
fn an_unrelated_or_hidden_row_cannot_complete_a_schedule() {
    for attr in ["class=related", "hidden", "data-access=private"] {
        let page = spaced().replace("<div>Zone", &format!("<div {attr}>Zone"));
        let text = parse(&page, "en").text;
        assert!(
            text.contains(CLOSE) && !text.contains(ROWS[1]),
            "{attr} {text}"
        );
    }
    for page in [
        spaced().replace(CUE, "Other events and offers in your area"),
        spaced().replace("<div>Zone 1", "<div hidden>Zone 1"),
        spaced().replace("<div>Zone 1", "<div data-private='true'>Zone 1"),
        spaced().replacen("<div>", "<div data-private='true'>", 1),
        spaced().replace("<div>Zone 2", "Another event<div>Zone 2"),
        format!(r#"<meta name="access" content="private">{}"#, spaced()),
    ] {
        let text = parse(&page, "en").text;
        assert!(!text.contains(ROWS[1]), "{text}");
    }
}

const EVENTS: [&str; 4] = [
    "6 May - Town Hall",
    "14 June - East Library",
    "22 July - Civic Centre",
    "1 September - The library of the coastal town",
];

fn list() -> String {
    format!(
        "<section><p itemprop=description><a href='/plan'>{LEAD}</a> {REST}</p>\
        <ul><li><a href='/other'>Other events offered in the town centre</a></li></ul>\
        <h2><b>Key dates for 2027</b></h2><ul><li>{}</li></ul><p>{CLOSE}</p></section>",
        EVENTS.join("</li><li>")
    )
}

#[test]
fn a_scored_list_item_keeps_the_heading_and_earlier_dates() {
    assert_eq!(
        parse(&list(), "en").text,
        format!(
            "{LEAD} {REST}\n\nKey dates for 2027\n\n{}\n\n{CLOSE}",
            EVENTS.join("\n\n")
        )
    );
}

#[test]
fn no_unrelated_or_private_opening_items() {
    for page in [
        list().replace("<li>6 May", "<li hidden>6 May"),
        list().replace("<li>6 May", "<li data-access='private'>6 May"),
        list().replace("<li>6 May", "<li><a href='/other'>6 May</a>"),
        list().replace("</h2><ul>", "</h2><ul class=related>"),
        list().replace("</h2><ul>", "</h2><ul data-article-id=other>"),
        format!(
            "<style>li:first-child {{ display: none }}</style>{}",
            list()
        ),
    ] {
        let text = parse(&page, "en").text;
        assert!(text.contains(CLOSE) && !text.contains(EVENTS[0]), "{text}");
    }
}

#[test]
fn the_entire_list_can_precede_the_first_scored_paragraph() {
    let last = "1 September - Harbour Park";
    let html = list().replace(EVENTS[3], last).replace("ul>", "ol>");
    // Ordered lists are a single paragraph; unordered lists keep item boundaries.
    let expected = EVENTS.join(" ").replace(EVENTS[3], last);
    assert_eq!(
        parse(&html.replace("ol>", "ul>"), "en").text,
        format!(
            "{LEAD} {REST}\n\nKey dates for 2027\n\n{}\n\n{CLOSE}",
            EVENTS.join("\n\n").replace(EVENTS[3], last)
        )
    );
    assert_eq!(
        parse(&html, "en").text,
        format!("{LEAD} {REST}\n\nKey dates for 2027\n\n{expected}\n\n{CLOSE}")
    );
    for change in [
        html.replace("</ol><p>", "</ol><h3>Other news</h3><p>"),
        html.replace("</ol><p>", "</ol><p data-story-url='/other'>"),
        html.replace("<li>6 May", "<li hidden>6 May"),
        html.replace("</ol><p>", "<li hidden>Excluded</li></ol><p>"),
    ] {
        let text = parse(&change, "en").text;
        assert!(!text.contains(EVENTS[0]), "{text}");
    }
}

const URL: &str = "https://city.example/timetable";
const TITLE: &str = "New timetable for the municipal voucher scheme";

fn published() -> String {
    format!(
        r#"<title>{TITLE}</title><meta property="og:type" content="article">
        <meta property="og:url" content="{URL}"><meta property="og:title" content="{TITLE}">
        <script type="application/ld+json">{{"@type":"NewsArticle","isAccessibleForFree":true,"headline":"{TITLE}","url":"{URL}","articleBody":"{LEAD} {REST} 19 October - Scripts only"}}</script>
        <script>const prices = {{"{{\"isPremium\":1}}":{{"data":[]}}}};</script>
        <h1>{TITLE}</h1>{}<aside><ul><li>20 November - Another panel</li></ul></aside>"#,
        list()
    )
}

#[test]
fn only_visible_rows_inside_the_selected_story_can_supply_dates() {
    let page = published();
    let text = emalpha_newspaper::parse_with_url(&page, URL, "en").text;
    assert_eq!(
        text,
        format!(
            "{LEAD} {REST}\n\nKey dates for 2027\n\n{}\n\n{CLOSE}",
            EVENTS.join("\n\n")
        )
    );
    for other in [
        page.replace("\"headline\":\"", "\"headline\":\"Other "),
        page.replace(
            "\"isAccessibleForFree\":true",
            "\"isAccessibleForFree\":false",
        ),
        page.replace("\"url\":\"", "\"url\":\"https://elsewhere.example/"),
        page.replace("<section>", "<section data-access='private'>"),
        page.replace("<section>", "<section data-private='true'>"),
        page.replace("<h2>", "<h2 data-article-id='foreign'>"),
        format!("<style>section {{display:none}}</style>{page}"),
        format!("<style>h2 b {{display:none}}</style>{page}"),
        page.replace("<section>", "<div itemprop=comment><section>") + "</div>",
        page.replace("<section>", "<div data-story-url='/different'><section>") + "</div>",
        page.replace("</h2><ul>", "</h2><ul data-story-url='/other'>"),
        format!(r#"<script>{{"isLocked":true}}</script>{page}"#),
        format!(r#"<meta name="access" content="paid">{page}"#),
    ] {
        let text = emalpha_newspaper::parse_with_url(&other, URL, "en").text;
        assert!(
            !text.contains(EVENTS[0])
                && !text.contains("Scripts only")
                && !text.contains("Another panel"),
            "{text}"
        );
    }
}

#[test]
fn plain_dates_must_be_visible_inside_their_own_story() {
    for attrs in [
        "itemprop=comment",
        "data-story-url='/elsewhere'",
        "data-paid=true",
    ] {
        let page = spaced().replacen("<div>", &format!("<div {attrs}>"), 1);
        let text = parse(&page, "en").text;
        assert!(!text.contains(ROWS[0]), "{attrs} {text}");
    }
    let page = spaced().replacen("<div>", "<div class=copy>", 1);
    for selector in [".copy", ".copy > div:nth-of-type(5)"] {
        let html = format!("<style>{selector} {{ display: none }}</style>{page}");
        let text = parse(&html, "en").text;
        assert!(!text.contains(ROWS[0]), "{selector} {text}");
    }
    let styled = format!("<style>.other {{display:none}}</style>{page}");
    assert_eq!(parse(&styled, "en").text, parse(&page, "en").text);
}

#[test]
fn an_active_restriction_overrides_a_public_description() {
    for denial in [
        r#"{"isPremium":true}"#,
        r#"window.state={"isPaywall":true}"#,
        r#"{"isAccessibleForFree":false}"#,
        r#"{"payload":"{\"isPremium\":1}"}"#,
        r#"{"{\"isPremium\":1}":{"isPremium":true}}"#,
    ] {
        let html = format!("<script>{denial}</script>{}", published());
        let text = emalpha_newspaper::parse_with_url(&html, URL, "en").text;
        assert!(!text.contains(EVENTS[0]), "{denial} {text}");
    }
}

#[test]
fn a_matching_description_cannot_overrule_a_restriction_or_correction() {
    let page = published();
    let mut wrong = Vec::new();
    for (case, other) in [
        (
            "microdata",
            format!(r#"<meta itemprop="isAccessibleForFree" content="false">{page}"#),
        ),
        (
            "members",
            page.replace(
                "\"isAccessibleForFree\":true",
                "\"isAccessibleForFree\":true,\"isMembersOnly\":true",
            ),
        ),
        (
            "draft",
            format!(
                r#"<script id="__NEXT_DATA__" type="application/json">{{"props":{{"pageProps":{{"article":{{"isDraft":true}}}}}}}}</script>{page}"#
            ),
        ),
        (
            "login",
            format!(
                r#"<script id="__NEXT_DATA__" type="application/json">{{"props":{{"pageProps":{{"article":{{"requiresLogin":true}}}}}}}}</script>{page}"#
            ),
        ),
        (
            "other post",
            page.replace("</h2><ul>", "</h2><ul data-post-url='/another'>"),
        ),
        (
            "password",
            page.replace("</h2><ul>", "</h2><ul data-password-protected=true>"),
        ),
        (
            "withdrawn dates",
            page.replace(
                "</h2><ul>",
                "</h2><ul style='text-decoration:line-through'>",
            ),
        ),
    ] {
        let text = emalpha_newspaper::parse_with_url(&other, URL, "en").text;
        if text.contains(EVENTS[0]) {
            wrong.push(case);
        }
    }
    assert!(wrong.is_empty(), "unexpected dates appeared in {wrong:?}");
}
