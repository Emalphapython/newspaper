use emalpha_newspaper::parse;
const INTRO:&str="The education minister visited the city on Thursday for a meeting with public school administrators.";
const BODY:&str="<p>During the meeting they discussed the challenges of preparing students for the exams.</p><p>The government has pledged to publish its plans by the end of the year.</p>";
#[test]
fn heading_with_confirmed_intro() {
    for lead in [
        format!("<p class='subtitle'>{INTRO}</p>"),
        format!("<div class='desc'><p>{INTRO}</p></div>"),
        format!("<div class='kopf'>{INTRO} Extra context.</div>"),
    ] {
        let page=format!("<meta property='og:description' content='{INTRO}'><article><header><h1>Planning for exams</h1>{lead}</header><div><div><div><div>{BODY}{BODY}{BODY}</div></div></div></div></article>");
        assert_eq!(parse(&page, "en").text.matches(INTRO).count(), 1);
        assert!(!parse(&page.replace("og:description", "other"), "en")
            .text
            .contains(INTRO));
        assert!(!parse(
            &page.replace(&lead, &format!("<div hidden>{lead}</div>")),
            "en"
        )
        .text
        .contains(INTRO));
    }
}
#[test]
fn repeated_heading_and_deck() {
    let page=format!("<main><header><h1>Planning for exams</h1><p class='chapo-article'>{INTRO}</p></header><p class='chapo-article'>{INTRO}</p><div><div><div><div>{BODY}{BODY}{BODY}</div></div></div></div></main>");
    assert_eq!(parse(&page, "en").text.matches(INTRO).count(), 1);
}
#[test]
fn second_heading_is_a_lede() {
    let page=format!("<meta property='og:description' content='{INTRO}'><h1>Planning for exams</h1><div><h1><span>{INTRO}</span></h1>{BODY}</div>");
    assert_eq!(parse(&page, "en").text.matches(INTRO).count(), 1);
}

#[test]
fn separate_introduction_below_title() {
    let page=format!("<meta property='og:description' content='{INTRO}'><article><header><section class='title'><h1>Planning for exams</h1></section></header><section class='article-body'><main><div class='text'><div class='kopf'>{INTRO} Additional details.</div></div><div><div><div><div>{BODY}{BODY}{BODY}</div></div></div></div></main></section></article>");
    assert_eq!(parse(&page, "en").text.matches(INTRO).count(), 1);
}

#[test]
fn an_excerpt_of_the_opening_is_not_an_extra_introduction() {
    let opening = "Officials will publish the full account of the city council meeting on Friday.";
    let story = format!(
        "<p>{opening}</p><p>Speakers called for action on school admissions.</p>{BODY}{BODY}"
    );
    for ending in [
        "Speakers called for action…",
        "Speakers called for […]",
        "Speakers called for act...",
    ] {
        let excerpt = format!("{opening} {ending}");
        let page = format!("<meta property='og:description' content='{excerpt}'><article><header><h1>School admissions</h1><p>{excerpt}</p></header><div><div><div><div>{story}</div></div></div></div></article>");
        let t = parse(&page, "en").text;
        assert_eq!(t.matches(opening).count(), 1, "{t}");
        assert!(t.contains("school admissions."));
    }
}

#[test]
fn no_hidden_or_unconfirmed_deck_extensions() {
    for flag in [
        "aria-hidden='TRUE'",
        "style='visibility:hidden'",
        "class='subscriber-only'",
        "class='premium'",
        "class='paywall'",
    ] {
        let page=format!("<meta property='og:description' content='{INTRO}'><article><header><h1>Planning for exams</h1><div class='kopf'>{INTRO}<span {flag}> Secret continuation.</span></div></header><div><div><div><div>{BODY}{BODY}{BODY}</div></div></div></div></article>");
        assert!(
            !parse(&page, "en").text.contains("Secret continuation"),
            "{flag}"
        );
    }
}
#[test]
fn empty_paragraph_cannot_link_detached_article() {
    let page=format!("<meta property='og:description' content='{INTRO}'><h1>Planning</h1><h1><span>{INTRO}</span></h1><p></p><article>{BODY}{BODY}</article>");
    assert!(!parse(&page, "en").text.contains(INTRO));
}
#[test]
fn hidden_intro_does_not_reappear() {
    for flag in ["aria-hidden='TRUE'", "style='visibility:hidden'"] {
        let page=format!("<meta property='og:description' content='{INTRO}'><article><header><h1>Planning for exams</h1><p {flag}>{INTRO}</p></header><div><div><div><div>{BODY}{BODY}{BODY}</div></div></div></div></article>");
        assert!(!parse(&page, "en").text.contains(INTRO));
    }
}
#[test]
fn a_page_with_subscription_options_can_still_have_a_public_intro() {
    let page=format!("<body class='news has-paywall'><article><header><h1>Planning for exams</h1><p class='subtitle'>{INTRO}</p></header><div><div><div><div>{BODY}{BODY}{BODY}</div></div></div></div></article></body>");
    let html = format!("<meta property='og:description' content='{INTRO}'>{page}");
    assert_eq!(parse(&html, "en").text.matches(INTRO).count(), 1);
}

#[test]
fn detached_summary_must_introduce_the_selected_body() {
    for class in ["excerpt", "shortdes"] {
        let page=format!("<meta property='og:description' content='{INTRO}'><h1>Planning for exams</h1><div><div class='{class}'><span>{INTRO}</span></div><article><div><div><div>{BODY}{BODY}{BODY}</div></div></div></article></div>");
        let t = parse(&page, "en").text;
        assert!(t.starts_with(INTRO), "{t}");
        assert_eq!(t.matches(INTRO).count(), 1);
        for other in [
            page.replace("og:description", "other"),
            page.replace("<article>", "</div><article>"),
            page.replace("<span>", "<span hidden>"),
        ] {
            assert!(!parse(&other, "en").text.contains(INTRO));
        }
    }
}
