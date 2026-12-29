use emalpha_newspaper::parse_with_url;

const URL: &str = "https://local.example/rates";
const TITLE: &str = "Central bank cuts lending rate to 3%";
const LEAD: &str = "The central bank cut the lending rate to 3% on Tuesday following a split vote.";
const END: &str = "Analysts at the meeting said the committee was likely to move again in April.";

fn report(head: &str, attrs: &str) -> String {
    let html = format!(
        "<title>{TITLE}</title>{head}<div class='related'><article {attrs}>\
         <h1>{TITLE}</h1><p>{LEAD}</p><p>{END}</p></article></div>"
    );
    parse_with_url(&html, URL, "en").text
}

#[test]
fn a_matching_headline_cannot_override_publication_or_visibility_flags() {
    for attrs in ["", "data-visible-count='3'"] {
        assert_eq!(report("", attrs), format!("{LEAD}\n\n{END}"), "{attrs}");
    }
    for attrs in [
        "data-requires-subscription='true'",
        "data-publication-status='draft'",
        "data-visible='false'",
        "data-visible='0'",
        "data-unpublished='true'",
    ] {
        let text = report("", attrs);
        assert!(text.is_empty(), "{attrs} exposed {text}");
    }
}

#[test]
fn a_matching_article_can_be_locked_in_page_state() {
    let state = serde_json::json!({"props": {"pageProps": {"article": {
        "headline": TITLE, "isAccessibleForFree": false, "isLocked": true
    }}}});
    let head = format!("<script id='__NEXT_DATA__' type='application/json'>{state}</script>");
    let text = report(&head, "");
    assert!(text.is_empty(), "{text}");
}

#[test]
fn login_instructions_alone_leave_retry_available() {
    let page = |body: &str| {
        let html = format!(
            "<title>{TITLE}</title><div class='share'><article><h1>{TITLE}</h1>\
             <p>Please log in to continue reading this article on our website.</p>\
             <p>You can register for a free account using the email address you used to subscribe.</p>\
             {body}</article></div>"
        );
        parse_with_url(&html, URL, "en").text
    };
    let mixed = page(&format!("<p>{LEAD}</p><p>{END}</p>"));
    assert!(mixed.contains(LEAD) && mixed.contains(END), "{mixed}");
    let controls = page("");
    assert!(controls.is_empty(), "{controls}");
}

#[test]
fn short_current_figures_outrank_a_longer_report_from_last_year() {
    let title = "Central bank rate decision";
    let current = "<p>Rates rose by 25 basis points to 4% on Tuesday.</p>\
                   <p>The vote was 6-3.</p><p>The change takes effect on May 1.</p>";
    for opening in [current.to_owned(), format!("<div>{current}</div>")] {
        let html = format!(
            "<title>{title}</title><main><h1>{title}</h1>{opening}<div class='related'>\
             <p>Last year's central bank rate decision caught investors by surprise when the committee raised rates by a full point.</p>\
             <p>The move took the rate from 2% to 3%, below the level that economists had forecast in the summer.</p>\
             <p>At the time, the governor defended the decision by saying inflation could rise further before the end of winter.</p>\
             <p>Five of the nine members voted to increase the benchmark, while the other four preferred to keep it unchanged.</p>\
             </div></main>"
        );
        let text = parse_with_url(&html, URL, "en").text;
        assert_eq!(
            text,
            "Rates rose by 25 basis points to 4% on Tuesday.\n\nThe vote was 6-3.\n\nThe change takes effect on May 1.",
            "{opening}"
        );
    }
}

#[test]
fn the_same_url_and_lead_can_have_a_rewritten_headline() {
    let url = "https://example.org/tunnel";
    let title = "Coastal railway approves funding for new mountain tunnel";
    let lead = "The coastal railway has approved funding for a new mountain tunnel after two years of consultations.";
    let tender = "The first contract covers a survey of the valley, with a tender for the construction work scheduled in September.";
    let opening = "A second track will open in the spring of 2032, cutting the journey between the two ports by almost forty minutes.";
    let html = format!(
        "<title>{title}</title><meta property='og:url' content='{url}'><main>\
         <article><h1>{title}</h1><p>{lead}</p></article>\
         <article class='with-related' data-url='{url}'><h1>Rail board backs new tunnel</h1>\
         <div itemprop='articleBody'><p>{lead}</p><p>{tender}</p><p>{opening}</p></div>\
         </article></main>"
    );
    for other in [
        url,
        "/tunnel/",
        "/tunnel#story",
        "/tunnel?view=full",
        "/article/revised",
    ] {
        let variant = html.replace(&format!("data-url='{url}'"), &format!("data-url='{other}'"));
        let text = parse_with_url(&variant, url, "en").text;
        assert_eq!(text, format!("{lead}\n\n{tender}\n\n{opening}"), "{other}");
    }
}

#[test]
fn a_hidden_widget_cannot_withhold_the_surrounding_public_paragraphs() {
    for hidden in ["hidden", "aria-hidden='true'", "style='display:none'"] {
        let html = format!(
            "<title>{TITLE}</title><article><h1>{TITLE}</h1>\
           <div class='social-economy'><p>{TITLE} after a split vote at its policy meeting today.</p><p>{LEAD}</p>\
           <div class='paywall' {hidden}><p>The next meeting was cancelled.</p></div>\
           <p>{END}</p></div></article>"
        );
        assert_eq!(
            parse_with_url(&html, URL, "en").text,
            format!("{TITLE} after a split vote at its policy meeting today.\n\n{LEAD}\n\n{END}")
        );
    }
}

#[test]
fn short_sentences_can_reverse_the_previous_decision() {
    let title = "Central bank decision";
    let first = "The committee voted against a rate increase.";
    let last = "The governor opposed a hike.";
    let report = format!("<p>{first}</p><p>{last}</p>");
    for current in [report.clone(), format!("<div>{report}</div>")] {
        let html = format!(
            "<title>{title}</title><article><h1>{title}</h1>{current}\
             <div class='related'><p>The previous central bank decision raised rates by a quarter of a point.</p>\
             <p>The governor voted in favor of the increase, citing rising consumer prices.</p>\
             <p>Officials projected that inflation would rise past the target by the end of the year.</p></div></article>"
        );
        assert_eq!(
            parse_with_url(&html, URL, "en").text,
            format!("{first}\n\n{last}")
        );
    }
}

#[test]
fn hidden_introduction_must_not_come_back_through_another_path() {
    let lead = "The board is offering a $7,300 bonus as part of the settlement.";
    let body = format!(
        "<main><h1>{TITLE}</h1><div class='standfirst'><p>{lead}</p></div>\
        <article><p>{LEAD}</p><p>{END}</p></article></main>"
    );
    let record = serde_json::json!({
        "@type":"NewsArticle", "url":URL, "headline":TITLE, "isAccessibleForFree":true,
        "hasPart":{"@type":"WebPageElement","isAccessibleForFree":false,"cssSelector":".standfirst"}
    });
    let state = format!("<script type='application/ld+json'>{record}</script>");
    let html = format!("<title>{TITLE}</title>{state}{body}");
    assert_eq!(
        parse_with_url(&html, URL, "en").text,
        format!("{LEAD}\n\n{END}")
    );
}

#[test]
fn article_membership_flags_cannot_be_overridden_by_a_heading() {
    let state = serde_json::json!({"@type":"NewsArticle","headline":TITLE,"isMembersOnly":true});
    let head = format!("<script type='application/ld+json'>{state}</script>");
    assert!(report(&head, "").is_empty());
}

#[test]
fn a_publisher_summary_can_identify_a_paraphrased_report_inside_a_layout_block() {
    let title = "Port dispute ends after weekend talks";
    let lead = "Dock workers voted to accept a new contract late on Sunday and will return to their posts at dawn.";
    let end = "The deal guarantees paid training for seasonal staff and ends a stoppage that lasted nine days.";
    let meta = format!(
        "<meta property='og:type' content='article'><meta property='og:title' content='{title}'>\
        <meta property='og:description' content='{lead}'><link rel='canonical' href='{URL}'>"
    );
    let html = format!(
        "<title>{title}</title>{meta}<article><h1>{title}</h1>\
        <div class='related'><p>{lead}</p><p>{end}</p></div></article>"
    );
    let parse = |h: &str| parse_with_url(h, URL, "en").text;
    assert_eq!(parse(&html), format!("{lead}\n\n{end}"));
    let group = format!("<p>{lead}</p><p>{end}</p>");
    for attrs in [
        "data-story-url='/other'",
        "data-article-id='other'",
        "data-href='/other'",
        "itemid='another'",
    ] {
        let different = html.replace(&group, &format!("<div {attrs}>{group}</div>"));
        assert!(!parse(&different).contains(end), "{attrs}");
    }
    let wrong = "The transport office approved a separate project to improve local roads and move the bus station.";
    for changed in [
        html.replace(&meta,""),
        html.replace(&format!("<p>{end}</p>"),&format!("<div data-story-url='/other'><p>{end}</p></div>")),
        html.replace(&format!("<p>{end}</p>"),&format!("<section role='article'><p>{end}</p></section>")),
        html.replace(&format!("<p>{end}</p>"),&format!("<aside>New edition</aside><p data-article-id='3'>{end}</p>")),
        html.replace(&format!("<p>{end}</p>"),&format!("<p data-story-url='/other'>{end}</p>")),
        html.replace(&format!("<p>{end}</p>"),&format!("<div class='byline'>By Jane</div><p>{end}</p>")),
        html.replace(URL,"https://local.example/another"),
        html.replace(&meta,&format!("{meta}<meta name='description' content='{wrong}'>")),
        html.replace(&meta,&format!("{meta}<meta property='og:description' content='{lead}'>")),
        html.replace(&meta,&format!("{meta}<meta property='og:url' content='/other'>")),
        html.replace("property='og:type' content='article'", "property='og:type' content='website'"),
        html.replace(&format!("<p>{lead}"), &format!("<p>{wrong}")),
        html.replace(&format!("<p>{lead}"), &format!("<p>{wrong}</p><p>{lead}")),
        html.replace("class='related'", "class='related' data-url='/another'"),
        html.replace("class='related'", "class='related' hidden"),
        html.replace("class='related'", "class='related' data-requires-subscription='true'"),
        html.replace("<div class", &format!("<p>{wrong}</p><div class")),
        html.replace(&meta,&format!(r#"{meta}<script type="application/ld+json">{{"@type":"NewsArticle","isAccessibleForFree":false}}</script>"#)),
    ] {
        let out=parse(&changed);
        assert!(!out.contains(end),"{changed} => {out}");
    }
}

#[test]
fn verified_summary_can_explain_a_different_number_than_the_headline() {
    let title = "Farm output reaches lowest level since 2017";
    let lead = "The latest figures put the wheat crop at 28 million tonnes after a dry winter across the major growing regions.";
    let end = "Agronomists said the ministry would release revised estimates after the final harvest in October.";
    let frame = |attrs: &str| {
        format!("<title>{title}</title><meta property='og:type' content='article'>\
         <meta property='og:title' content='{title}'><meta property='og:description' content='{lead}'>\
         <meta property='og:url' content='{URL}'><article><h1>{title}</h1><div class='related'>\
         <div {attrs}><p>{lead}</p><p>{end}</p></div></div></article>")
    };
    assert_eq!(
        parse_with_url(&frame(""), URL, "en").text,
        format!("{lead}\n\n{end}")
    );
    for attrs in [
        "data-story-url='/other'",
        "data-article-id='other'",
        "data-href='/other'",
        "itemid='another'",
        "class='byline'",
    ] {
        let text = parse_with_url(&frame(attrs), URL, "en").text;
        assert!(!text.contains(end), "{attrs} {text}");
    }
}

#[test]
fn an_unmarked_child_must_not_change_the_owner_of_a_matching_headline() {
    let lead = "Central bank cuts lending rate to 3% at a hastily arranged meeting last night.";
    for flags in [
        "data-story-url='/elsewhere'",
        "data-href='/other'",
        "data-unpublished='true'",
    ] {
        let html = format!(
            "<title>{TITLE}</title><article><h1>{TITLE}</h1><div class='share'>\
            <p><span {flags}>{lead}</span></p><p>{END}</p></div></article>"
        );
        let text = parse_with_url(&html, URL, "en").text;
        assert!(text.is_empty(), "{flags} {text}");
    }
}

#[test]
fn read_the_publication_status_of_the_main_record_only() {
    let head = |p| {
        format!(
            r#"<script id="__NEXT_DATA__" type="application/json">{{"props":{{"pageProps":{p}}}}}</script>"#
        )
    };
    for flag in [
        serde_json::json!({"isMembersOnly":true}),
        serde_json::json!({"isPublished":false}),
    ] {
        for name in ["article", "post"] {
            let mut state = flag.clone();
            state["headline"] = TITLE.into();
            state["url"] = URL.into();
            let p = serde_json::json!({(name):state});
            let text = report(&head(p), "");
            assert!(text.is_empty(), "{name} {flag} {text}");
        }
        let unrelated = serde_json::json!({"article":{"headline":TITLE,"isPublished":true},"recommendations":[flag]});
        assert_eq!(report(&head(unrelated), ""), format!("{LEAD}\n\n{END}"));
    }
}
