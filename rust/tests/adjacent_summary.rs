use emalpha_newspaper::parse_with_url;

const URL: &str = "https://news.example/transit";
const TITLE: &str = "Council agrees to reopen the harbor for local ferries";
const LEAD: &str = "Passengers aged 16 through 21 qualify for half-price journeys starting Monday.";
const FIRST: &str = "The city council has voted to reopen the harbor to the public after a year of repairs to the deck and the piers on the south bank.";
const END: &str = "The company will schedule two trips to the islands in the morning and two more in the evening when the summer season begins.";

fn page(front: &str) -> String {
    format!(
        "<title>{TITLE}</title><meta property='og:title' content='{TITLE}'>\
         <meta property='og:description' content='{LEAD}'><meta name='description' content='{LEAD}'>\
         <main><div>{front}<div><p>{FIRST}</p><p>{END}</p></div></div></main>"
    )
}

fn text(html: &str) -> String {
    parse_with_url(html, URL, "en").text
}

#[test]
fn keep_a_corroborated_visible_fact_despite_a_low_stopword_count() {
    for front in [
        format!("<div><h1>{TITLE}</h1></div><p>{LEAD}</p>"),
        format!("<h1>{TITLE}</h1><div>{LEAD}</div><div></div>"),
        format!("<header><div><h1>{TITLE}</h1><p>{LEAD}</p></div></header><div></div>"),
    ] {
        let html = page(&front);
        assert_eq!(text(&html), [LEAD, FIRST, END].join("\n\n"), "{front}");
        let duplicate = html.replace(&format!("<p>{FIRST}"), &format!("<p>{LEAD}</p><p>{FIRST}"));
        assert_eq!(text(&duplicate), [LEAD, FIRST, END].join("\n\n"));
    }
}

#[test]
fn a_description_cannot_supply_or_authorize_an_unrelated_passage() {
    let front = format!("<div><h1>{TITLE}</h1></div><p>{LEAD}</p>");
    let html = page(&front);
    for attr in [
        "hidden",
        "aria-hidden='true'",
        "style='display:none'",
        "data-private='true'",
        "data-article-id='3'",
        "data-story-url='/other'",
        "data-status='draft'",
        "class='paywall'",
        "class='author'",
        "class='newsletter'",
        "class='ticker'",
        "class='related'",
        "itemprop='author'",
        "data-author='writer'",
        "data-ticker='CIT'",
        "data-post-url='/other'",
        "role='navigation'",
    ] {
        let changed = html.replacen("<p>", &format!("<p {attr}>"), 1);
        assert_eq!(text(&changed), [FIRST, END].join("\n\n"), "{attr}");
    }
    for changed in [
        html.replace(&format!("<p>{LEAD}</p>"), ""),
        html.replacen(LEAD, "A different article", 1),
        html.replace("<h1>", "<h1 hidden>"),
        html.replace("<h1>", "<h1>Earlier "),
        html.replace("<main>", "<main><h1>Other story</h1>"),
        html.replace(
            "<main>",
            "<link rel='canonical' href='https://news.example/other'><main>",
        ),
        html.replace("<main>", "<script>{\"isLocked\":true}</script><main>"),
        html.replace("<main>", "<meta name='access' content='private'><main>"),
        html.replace("<main>", "<style>main > div > p { display:none }</style><main>"),
        html.replace("<main>", "<style>main > div { visibility:hidden }</style><main>"),
        html.replace("<div><h1>", "<article><h1>").replace("</h1></div>", "</h1></article>"),
        html.replace("<main>", "<meta property='og:title' content='Other'><main>"),
        html.replace("<main>", "<meta name='premium' content='true'><main>"),
        html.replace("<main>", r#"<script type='application/ld+json'>{"@type":"NewsArticle","headline":"Another story","isAccessibleForFree":true}</script><main>"#),
        html.replace("<main>", r#"<script type='application/ld+json'>{"@type":"Article","isAccessibleForFree":false}</script><main>"#),
        html.replace("</p><div>", "</p><div role='heading'>Another story</div><div>"),
        html.replace("</p><div>", "</p><h2>Another report</h2><div>"),
        html.replace("</p><div>", "</p><article></article><div>"),
        html.replace("</p><div>", "</p><div data-story-url='/another'>"),
        html.replace(
            &format!("<p>{FIRST}"),
            &format!("<p itemprop='comment'>{FIRST}"),
        ),
    ] {
        let body = text(&changed);
        assert!(body.contains(END) && !body.contains(LEAD), "{changed}");
    }
}

#[test]
fn long_paragraphs_and_unspaced_text_keep_their_own_visible_summary() {
    let long_first = [FIRST; 5].join(" ");
    let long_end = [END; 5].join(" ");
    for (language, title, lead, first, end) in [
        (
            "en",
            TITLE,
            "Travelers under the age of 21 qualify for a discount until the end of March.",
            long_first.as_str(),
            long_end.as_str(),
        ),
        (
            "zh",
            "市议会表决通过新的渡船票价方案",
            "从下周一开始，年满十六岁但未满二十二岁的乘客凭学生证购买码头至南岛的往返车船票，可以享受半价优惠。每天晚上最后一班渡船也将延迟半个小时发船。",
            "当地政府表示，这项措施将有助于缓解假期交通压力，并且鼓励年轻人参加校外活动。",
            "由于改造工程已经完工，目前工作人员正在对码头周围设施进行最后一次安全检查。",
        ),
    ] {
        let html = format!(
            "<title>{title} - Harbor Desk</title><meta property='og:title' content='{title} - Harbor Desk'>\
             <meta property='og:site_name' content='Harbor Desk'><meta property='og:description' content='{lead}'>\
             <meta name='description' content='{lead}'><div><h1>{title}</h1><div><p>{lead}</p></div>\
             <div></div><div><p>{first}</p><p>{end}</p></div></div>"
        );
        let body = |s: &str| parse_with_url(s, URL, language).text;
        assert_eq!(body(&html), [lead, first, end].join("\n\n"));
        let other = html.replace("content='Harbor Desk'", "content='Another Desk'");
        assert_eq!(body(&other), [first, end].join("\n\n"));
    }
}

#[test]
fn corrections_and_other_stories_cannot_be_skipped_around_a_matching_lead() {
    let heading = format!("<h1>{TITLE}</h1>");
    let lead = format!("<p>{LEAD}</p>");
    let body = [FIRST, END].join("\n\n");
    for break_in_story in [
        "<a href='/other' rel='bookmark'>Another report</a>",
        "<strong>Withdrawn by court order</strong>",
        "<div>Disputed</div>",
        "<small>Superseded</small>",
        "Expired.",
    ] {
        for front in [
            format!("{heading}{break_in_story}{lead}"),
            format!("{heading}{lead}{break_in_story}"),
        ] {
            assert_eq!(text(&page(&front)), body, "{front}");
        }
    }
    for front in [
        format!("<h1>{TITLE}</h1><p>{LEAD}</p>"),
        format!("<h1>{TITLE}</h1><div><p>{LEAD}</p></div>"),
    ] {
        let amended =
            page(&front).replace(&format!("<p>{FIRST}"), &format!("Withdrawn.<p>{FIRST}"));
        assert!(!text(&amended).contains(LEAD), "{front}");
    }
    for wrapper in [
        "del",
        "s",
        "strike",
        "blockquote cite='/other'",
        "div data-href='/other'",
        "div role='comment'",
        "div style='font-size:0px'",
        "div itemprop='relatedLink'",
        "div style='text-decoration:line-through'",
        "div data-password-protected='true'",
        "div style='position:absolute; left:-999em'",
        "div style='color:transparent'",
    ] {
        let tag = wrapper.split_whitespace().next().unwrap();
        let front = format!("{heading}<{wrapper}>{lead}</{tag}>");
        assert_eq!(text(&page(&front)), body, "{wrapper}");
    }
}

#[test]
fn disagreeing_records_and_editorial_notes_interrupt_the_opening() {
    let front = format!("<h1>{TITLE}</h1><p>{LEAD}</p>");
    let source = page(&front);
    for record in [
        format!(r#"{{"@type":"NewsArticle","headline":"{TITLE}","url":"{URL}","@id":"/other"}}"#),
        format!(
            r#"{{"@type":"NewsArticle","headline":"{TITLE}","url":"{URL}","description":"Withdrawn."}}"#
        ),
        r#"{"@type":"BlogPosting","headline":"Another story"}"#.to_string(),
    ] {
        let changed = source.replace(
            "<main>",
            &format!("<script type='application/ld+json'>{record}</script><main>"),
        );
        assert_eq!(text(&changed), [FIRST, END].join("\n\n"), "{record}");
    }
    for class in ["editor-note", "archived", "deleted", "correction"] {
        let changed = source.replacen("<p>", &format!("<p class='{class}'>"), 1);
        assert_eq!(text(&changed), [FIRST, END].join("\n\n"), "{class}");
    }
}

#[test]
fn page_style_names_do_not_cancel_a_verified_fare_rule() {
    let lead = format!("<div><h1>{TITLE}</h1></div><p>{LEAD}</p>");
    let bare = page(&lead);
    for layout in [
        bare.replace("<main>", "<main class='footer-gap'>"),
        bare.replace("<main>", "<body class='no-sidebar'><main>"),
        bare.replace("<main><div>", "<main><div class='has-sidebar-content'>"),
        bare.replace(
            &format!("<p>{FIRST}"),
            &format!("<p class='widget-container'>{FIRST}"),
        ),
    ] {
        assert_eq!(text(&layout), [LEAD, FIRST, END].join("\n\n"));
        let private = layout.replace(
            "</title>",
            "</title><meta name='isAccessibleForFree' content='false'>",
        );
        assert_eq!(text(&private), [FIRST, END].join("\n\n"));
        for css in [
            "opacity:0",
            "visibility:hidden",
            "transform:scale(0)",
            "color:transparent",
            "font-size:0",
        ] {
            let hidden = format!("<style>main > div > p{{{css}}}</style>{layout}");
            assert!(!text(&hidden).contains(LEAD), "{css}");
        }
        let other = layout.replace(
            "og:description' content='",
            "og:description' content='Older ",
        );
        assert!(!text(&other).contains(LEAD));
    }
}

#[test]
fn a_superseded_summary_cannot_reintroduce_the_old_terms() {
    for state in [
        "stale",
        "expired",
        "superseded",
        "previous-version",
        "outdated",
    ] {
        let html = page(&format!(
            "<h1>{TITLE}</h1><p class='{state} widget'>{LEAD}</p>"
        ));
        assert_eq!(text(&html), [FIRST, END].join("\n\n"), "{state}");
    }
}

#[test]
fn a_corrected_figure_in_the_selected_body_takes_priority() {
    let summary = page(&format!("<h1>{TITLE}</h1><p class='widget'>{LEAD}</p>"));
    let corrected="The council corrected the fare to 2.15 per crossing after a decimal error in a previous release.";
    let example = |line: &str| text(&summary.replace(LEAD, line).replace(FIRST, corrected));
    // The normal scorer retained both the earlier announcement and the
    // correction. Keep the complete context when the author supplies it.
    let previous = "The council originally announced a fare of 8.95 per crossing on the new route.";
    assert_eq!(example(previous), [previous, corrected, END].join("\n\n"));
    // A separate unscored summary alone cannot add a competing fare.
    let standalone = "Ferry fares stood at 8.95 under the initial proposal.";
    assert_eq!(example(standalone), [corrected, END].join("\n\n"));
    let unscored = "Passengers aged 16 through 21 qualify for 8.95 rides starting Monday.";
    assert_eq!(example(unscored), [corrected, END].join("\n\n"));

    let stale = "Passengers aged 16 through 21 qualify for a 70% discount starting Monday.";
    let discount = |body: &str| text(&summary.replace(LEAD, stale).replace(FIRST, body));
    for body in [
        "The council corrected the ferry discount for passengers aged 16 through 21 to 10% after an earlier announcement said 70%.",
        "The council confirmed that an earlier announcement of 70% was incorrect and that passengers qualify for only 10%.",
        "The council corrected the ferry discount for passengers aged 16 through 21 to 10 percent after a clerical error in a previous release.",
    ] {
        assert_eq!(discount(body), [body, END].join("\n\n"));
    }
    // A separate amount and dates do not contradict an agreed discount.
    let terms = "The council approved a 70% discount for passengers from 2026-01-01 through 2027-06-30 and set an adult fare of $2.15.";
    assert_eq!(discount(terms), [stale, terms, END].join("\n\n"));
    let fare = "Passengers aged 16 through 21 qualify for a $7 discount starting Monday.";
    let revised = "The council approved a $5 discount for passengers for the 2026-27 season, replacing an earlier proposed $7 for the winter.";
    let html = summary.replace(LEAD, fare).replace(FIRST, revised);
    assert_eq!(text(&html), [revised, END].join("\n\n"));
}
