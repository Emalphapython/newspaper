use emalpha_newspaper::parse_with_url;
use serde_json::json;

const URL: &str = "https://paper.example/commuters";
const TITLE: &str = "County expands the commuter rebate";
const OPEN: &str = "The county council has approved an increase in the commuter rebate for residents who use public transport.";
const END: &str =
    "Officials will publish a report on the number of passengers who apply at the end of the year.";
const AMOUNT: &str = "How much is the new commuter rebate?";
const CHANGE: &str = "The monthly commuter rebate increases from $19.50 to $38.75.";
const ELIGIBILITY: &str = "Which commuter trips qualify?";
const RULE: &str = "The commuter rebate covers trips by bus and train.";
const LIMIT: &str = "A passenger cannot claim the commuter rebate for a taxi.";
const TRIPS: &str = "How many trips qualify for the rebate?";
const TABLE: &str = "<table><tr><td><p>Route</p></td><td><p>Limit</p></td></tr><tr><td><p>City bus</p></td><td><p>18 trips</p></td></tr><tr><td><p>Train</p></td><td><p>12 trips</p></td></tr></table>";

fn accordion(i: usize, name: &str, body: &str) -> String {
    format!(
        r##"<div><div id="q{i}"><a href="#a{i}" aria-controls="a{i}" aria-expanded="false">{name}</a></div><div id="a{i}" aria-labelledby="q{i}"><div>{body}</div></div></div>"##
    )
}

fn details(_: usize, q: &str, a: &str) -> String {
    format!("<details open><summary>{q}</summary><div>{a}</div></details>")
}

fn button(i: usize, q: &str, a: &str) -> String {
    format!(
        r#"<div><h3><button id="q{i}" aria-controls="a{i}" aria-expanded="true">{q}</button></h3><div id="a{i}" aria-labelledby="q{i}">{a}</div></div>"#
    )
}

fn page(row: fn(usize, &str, &str) -> String) -> String {
    let answers = [
        (AMOUNT, CHANGE, CHANGE),
        (
            ELIGIBILITY,
            &format!("{RULE} {LIMIT}"),
            &format!("<p>{RULE}</p><p>{LIMIT}</p>"),
        ),
        (TRIPS, "Route Limit City bus 18 trips Train 12 trips", TABLE),
    ];
    let mut rows = String::new();
    let mut questions = Vec::new();
    for (i, (name, text, body)) in answers.iter().enumerate() {
        questions.push(
            json!({"@type":"Question","name":name,"acceptedAnswer":{"@type":"Answer","text":text}}),
        );
        rows.push_str(&row(i, name, body));
    }
    let faq = json!({"@type":"FAQPage","mainEntity":questions});
    let post =
        json!({"@type":"BlogPosting","url":URL,"headline":TITLE,"mainEntityOfPage":{"@id":URL}});
    format!(
        r#"<title>{TITLE}</title><link rel="canonical" href="{URL}"><meta property="og:url" content="{URL}"><meta property="og:type" content="article"><meta property="og:title" content="{TITLE}">
    <main><script type="application/ld+json">{post}</script><script type="application/ld+json">{faq}</script>
    <h1>{TITLE}</h1><article><div class="article-body"><p>{OPEN}</p><p>{END}</p><div data-faq-block="true">{rows}</div></div></article></main>"#
    )
}

fn text(html: &str) -> String {
    parse_with_url(html, URL, "en").text
}

#[test]
fn the_whole_report_precedes_each_answer_and_table_row_exactly_once() {
    let expected = [
        OPEN,
        END,
        AMOUNT,
        CHANGE,
        ELIGIBILITY,
        RULE,
        LIMIT,
        TRIPS,
        "Route Limit",
        "City bus 18 trips",
        "Train 12 trips",
    ]
    .join("\n\n");
    for html in [
        page(accordion),
        page(|_, q, a| format!("<div><h3>{q}</h3><div>{a}</div></div>"))
            .replace("BlogPosting", "NewsArticle"),
        page(details),
        page(button),
        page(|i, q, a| {
            format!(
                r##"<div><div id="q{i}"><a href="#a{i}" data-target="#A{i}" aria-controls="A{i}" aria-expanded="false"><span>{q}</span><i aria-hidden="true"></i></a></div>
            <div id="A{i}" aria-labelledby="q{i}"><div class="tool-edit"><i aria-hidden="true"></i><span>Edit Content</span></div><div>{a}</div></div></div>"##
            )
        }),
    ] {
        assert_eq!(text(&html), expected);
    }
}

#[test]
fn missing_or_disputed_answers_never_come_from_a_script() {
    let html = page(accordion);
    let selected = format!("{OPEN}\n\n{END}");
    for (from, to) in [
        ("FAQPage", "WebPage"),
        ("<main>", "<main><article></article>"),
        ("<main>", "<main><div id='a1'></div>"),
        ("<main>", "<main><div id='q1'></div>"),
        ("aria-controls=\"a0\"", "aria-controls=\"a1\""),
        ("aria-labelledby=\"q0\"", "aria-labelledby=\"q1\""),
        ("id=\"a0\"", "hidden id=\"a0\""),
        ("id=\"q0\"", "data-access='paid' id=\"q0\""),
        ("<a href", "<a aria-disabled='true' href"),
        ("<a href", "<a data-target='#wrong' href"),
        ("<p>18 trips", "<p>1<span hidden>8</span> trips"),
        ("<p>18 trips", "<p>1 <b>8</b> trips"),
        ("<p>12 trips", "<p><del>12</del> trips"),
        ("<p>City bus", "<p data-private='true'>City bus"),
        ("<p>City bus", "<p class='extra'>City bus"),
        ("<p>City bus", "<p data-story-url='/other'>City bus"),
        ("<p>Train", "<p role='article'>Train"),
        ("<p>Train", "<p style='text-decoration:line-through'>Train"),
        ("<p>Train", "<p class='sponsored'>Train"),
        ("<p>Train", "Corrected below:<p>Train"),
        ("<p>Train", "<p>Former route"),
        ("<p>Train", "<p data-paywall='true'>Train"),
        (r#""Answer""#, r#""Answer","isPrivate":true"#),
        (
            r#""FAQPage""#,
            r#""FAQPage","url":"https://paper.example/other""#,
        ),
        (
            r#""BlogPosting""#,
            r#""BlogPosting","isAccessibleForFree":false"#,
        ),
        (r#""FAQPage""#, r#""FAQPage","about":"Old subsidy""#),
        ("data-faq-block", "class='related' data-faq-block"),
        ("data-faq-block", "class='archive' data-faq-block"),
        ("data-faq-block", "class='old' data-faq-block"),
        ("data-faq-block", "data-article-id='other' data-faq-block"),
        ("data-faq-block", "role='feed' data-faq-block"),
        ("data-faq-block", "class='extra' data-faq-block"),
        ("<script", "<script hidden"),
        ("<script", "<script src='/other'"),
        ("<title>", "<meta name='access' content='paid'><title>"),
        (URL, "https://paper.example/other"),
    ] {
        let changed = html.replacen(from, to, 1);
        assert_ne!(changed, html);
        assert_eq!(
            text(&format!("<style>.extra{{display:none}}</style>{changed}")),
            selected,
            "{from} to {to}"
        );
    }
}

#[test]
fn a_disputed_digit_or_verdict_cannot_reappear_from_stale_metadata() {
    let html = page(accordion);
    for changed in [
        html.replacen("<script", "<div hidden><script", 1).replacen(
            "</script>",
            "</script></div>",
            1,
        ),
        html.replace(&format!("<div>{CHANGE}"), "<div>The rebate was withdrawn."),
        html.replace("$38.75.</div>", "$387.5.</div>"),
        html.replace("<p>A passenger cannot", "<p>A passenger can"),
        html.replace(
            "<p>A passenger cannot",
            "<p>A passenger can<span hidden>not</span>",
        ),
        html.replace(
            "<p>A passenger cannot",
            "<p>A passenger can<span class='extra'>not</span>",
        ),
        html.replace(
            "<div><p>The commuter",
            "<div><div class='tool-edit'><i aria-hidden='true'></i>Withdrawn:</div><p>The commuter",
        ),
    ] {
        assert_ne!(html, changed);
        assert_eq!(
            text(&format!("<style>.extra{{display:none}}</style>{changed}")),
            format!("{OPEN}\n\n{END}")
        );
    }
}

#[test]
fn already_selected_prose_is_not_repeated() {
    let html = page(accordion);
    for part in [CHANGE, RULE, LIMIT] {
        let changed = html.replace(&format!("<p>{END}"), &format!("<p>{part}</p><p>{END}"));
        assert_eq!(text(&changed).matches(part).count(), 1, "{part}");
    }
}

#[test]
fn do_not_cross_a_correction_or_link_to_another_story() {
    let html = page(accordion);
    let marker = r#"data-faq-block="true">"#;
    for before in [
        "These figures were withdrawn last month.",
        "<strong>Previous rules, now superseded</strong>",
        "<h3><a href='/other'>Questions about the commuter rebate</a></h3>",
        "<h3>Questions about the previous commuter rebate</h3>",
        "<a href='/another' rel='bookmark'>Budget for another county</a>",
        "<h2>FAQ</h2> Withdrawn.",
        "<h2 data-story-url='/other'>FAQ</h2>",
        "<div class='correction'><h2>FAQ</h2></div>",
    ] {
        let changed = html.replace(marker, &format!("{marker}{before}"));
        assert_eq!(text(&changed), format!("{OPEN}\n\n{END}"), "{before}");
    }
    for before in [
        "<h2>FAQ</h2>",
        "<h4>Frequently Asked Questions</h4>",
        "<h2>Questions about the commuter rebate</h2>",
    ] {
        assert_eq!(
            text(&html.replace(marker, &format!("{marker}{before}"))),
            text(&html),
            "{before}"
        );
    }
}

#[test]
fn a_native_control_cannot_override_ownership_or_publication_status() {
    for (html, tag) in [(page(details), "<details"), (page(button), "<button")] {
        assert!(text(&html).contains(CHANGE));
        for attr in [
            "data-article-id='other'",
            "data-story-url='/another'",
            "data-password-protected='true'",
            "data-publication-status='draft'",
            "data-deleted='true'",
            "data-is-accessible-for-free='false'",
            "style='content-visibility:hidden'",
            "role='feed'",
        ] {
            let changed = html.replacen(tag, &format!("{tag} {attr}"), 1);
            assert_eq!(text(&changed), format!("{OPEN}\n\n{END}"), "{tag} {attr}");
        }
    }
}

#[test]
fn a_flattened_answer_cannot_confirm_column_positions_or_the_sign_of_an_amount() {
    let html = page(accordion);
    let styled = format!("<style>td::before{{content:'−'}}</style>{html}");
    assert_eq!(text(&styled), format!("{OPEN}\n\n{END}"));
    for table in [
        TABLE.replace("<tr>", "<tr><td></td>"),
        TABLE.replace("<td><p>18 trips", "<td></td><td><p>18 trips"),
        TABLE.replace("<td><p>18 trips", "<td colspan='2'><p>18 trips"),
        TABLE.replace("<td><p>City bus", "<td rowspan='2'><p>City bus"),
        TABLE.replace(
            "<p>18 trips",
            "<p><img src='/minus.svg' alt='minus'>18 trips",
        ),
        TABLE.replace("<td><p>18 trips", "<td class='fall'><p>18 trips"),
        TABLE.replace(
            "<td><p>18 trips",
            "<td><img alt='not eligible'></td><td><p>18 trips",
        ),
        TABLE.replace("<p>18 trips", "<p><abbr title='Old limit'>18 trips</abbr>"),
    ] {
        let changed = html.replace(TABLE, &table);
        assert_ne!(changed, html);
        assert_eq!(text(&changed), format!("{OPEN}\n\n{END}"), "{table}");
    }
}

#[test]
fn an_icon_or_control_can_reverse_a_prose_answer() {
    let html = page(accordion);
    for tag in [
        "<img src='/no.svg' alt='Not eligible:'>",
        "<i aria-hidden='true' class='fa fa-minus'></i>",
        "<input value='Withdrawn'>",
        "<span title='Former terms'></span>",
    ] {
        let changed = html.replace(&format!("<p>{RULE}"), &format!("<p>{tag}{RULE}"));
        assert_eq!(text(&changed), format!("{OPEN}\n\n{END}"), "{tag}");
    }
}

#[test]
fn the_end_of_a_widget_need_not_be_the_end_of_the_story() {
    let html = page(accordion);
    for notice in [
        "<p>Updated: These rates no longer apply.</p>",
        "<div><strong>This FAQ is withdrawn.</strong></div>",
        "These rates no longer apply.",
        "<h3>Correction</h3><p>Only bus trips qualify.</p>",
        "<h3>Disclaimer</h3><h3>Correction</h3><strong>Cancelled</strong>",
        "<h3>Disclaimer</h3><div class='correction'>Cancelled</div>",
        "<h3 class='veil'>Disclaimer</h3><strong>Cancelled</strong>",
    ] {
        let changed = format!(
            "<style>.veil{{display:none}}</style>{}",
            html.replace("</article>", &format!("{notice}</article>"))
        );
        assert!(!text(&changed).contains(CHANGE), "{notice}");
    }
    let changed = html.replace("</article>", "<div><h3>Disclaimer</h3></div></article>");
    assert_eq!(text(&changed), text(&html));
}

#[test]
fn withdrawn_or_disabled_answers_cannot_be_added_back() {
    let html = page(accordion);
    for attr in [
        "class='withdrawn'",
        "class='superseded'",
        "aria-disabled='true'",
        "data-publication-status='retracted'",
    ] {
        let changed = html.replace("data-faq-block", &format!("{attr} data-faq-block"));
        assert_eq!(text(&changed), format!("{OPEN}\n\n{END}"), "{attr}");
    }
    assert_eq!(
        text(&format!("<meta name='premium' content='true'>{html}")),
        format!("{OPEN}\n\n{END}")
    );
}
