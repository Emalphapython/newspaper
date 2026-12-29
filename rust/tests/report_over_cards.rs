use emalpha_newspaper::parse_with_url;

const URL: &str = "https://journal.example.org/finances/353";
const TITLE: &str = "Council approves funding for the new rail station";
const OPEN: &str =
    "The central bank gave the city government an additional loan to fund its new railway station next year.";
const CLOSE: &str =
    "The finance minister said the budget will be increased by 23 percent after the vote on Friday.";
const CARD: &str = "The cricket team will leave for an international match next week";

fn story(lead: &str, detail: &str) -> String {
    let continuation = (0..7)
        .map(|i| format!("<br><br>{detail} {i}."))
        .collect::<String>();
    format!("<article><p>{lead}{continuation}</p></article>")
}

fn cards(text: &str, count: usize, nested: bool) -> String {
    let mut out = String::from("<section><div>");
    for id in 0..count {
        let heading = if nested {
            format!("<img><div><p>Today</p><h6>{text} {id}</h6></div>")
        } else {
            format!("<h3>{text} {id}</h3>")
        };
        out.push_str(&format!("<div>{heading}<a href='/local/{id}'></a></div>"));
    }
    out + "</div></section>"
}

fn page(article: &str, panel: &str, description: &str) -> String {
    format!(
        "<head><meta property='og:type' content='article'><meta property='og:url' content='{URL}'>
        <meta property='og:title' content='{TITLE}'>
        <meta property='og:description' content='{description}'></head>
        <body><main><div><h1>{TITLE}</h1><div>{article}</div></div>{panel}</main></body>"
    )
}

#[test]
fn an_overlay_link_on_each_headline_cannot_outscore_the_matching_report() {
    for (lang, lead, detail, teaser) in [
        ("en", OPEN, CLOSE, CARD),
        (
            "bn",
            "নতুন বছরের প্রথম দিকে রাজধানীর আন্তর্জাতিক আর্থিক সম্মেলনে অংশ নেবেন শতাধিক বিনিয়োগকারী।",
            "সরকারি প্রতিবেদনে বলা হয়েছে, আগামী মাসে এই প্রকল্পে বিনিয়োগ বাড়বে প্রায় ৩০ শতাংশ।",
            "এবার সেরা ফুটবল দল নির্বাচন করবে ক্রীড়া সংস্থা",
        ),
    ] {
        let article = story(lead, detail);
        let clean = parse_with_url(&page(&article, "", lead), URL, lang);
        assert!(clean.text.contains(lead) && clean.text.contains(&format!("{detail} 6.")));
        for count in [5, 35, 60] {
            for nested in [false, true] {
                let out = parse_with_url(
                    &page(&article, &cards(teaser, count, nested), lead),
                    URL,
                    lang,
                );
                assert!(
                    out.text.contains(lead),
                    "{lang} count={count} nested={nested}"
                );
                assert!(!out.text.contains(teaser));
                assert_eq!(out.text, clean.text);
                assert_eq!(out.title, clean.title);
                assert_eq!(out.publish_date, clean.publish_date);
            }
        }
    }
}

#[test]
fn a_description_alone_does_not_replace_the_unmarked_report() {
    let teaser = story(OPEN, CLOSE);
    let reporting = format!("<section><div>{}</div></section>", (0..45).map(|i| format!(
        "<div><p>The rail authority said on Friday that the budget was rejected in the final vote {i}.</p></div>"
    )).collect::<String>());
    for other in [
        reporting.clone(),
        reporting.replace("</div>", "<a href='/transcript'></a></div>"),
        reporting.replace("</div>", "<a href='#footnote'></a></div>"),
    ] {
        let out = parse_with_url(&page(&teaser, &other, OPEN), URL, "en");
        assert!(out.text.contains("rejected in the final vote"));
        assert!(!out.text.contains(CLOSE));
    }
}

#[test]
fn an_inactive_or_conflicting_story_does_not_gain_identity_from_the_summary() {
    let main = story(OPEN, CLOSE);
    let list = cards(CARD, 45, true);
    for html in [
        page(&main.replace("<article>", "<article hidden>"), &list, OPEN),
        page(&main.replace("<p>", "<p aria-hidden='true'>"), &list, OPEN),
        page(
            &main,
            &list,
            "The government instead decided to cancel work on this project indefinitely.",
        ),
        page(&main, &list, OPEN).replace("og:description", "data-not-description"),
    ] {
        let text = parse_with_url(&html, URL, "en").text;
        assert!(!text.contains(CLOSE), "uncorroborated lead selected");
    }
}

#[test]
fn numbered_sections_with_reporting_and_footnotes_are_not_a_headline_list() {
    let lead = format!("<article><p>{OPEN}</p></article>");
    let research = (0..12).map(|i| format!(
        "<div><h3>Regional result {i}</h3><p>The regional authority reported a rise of {i} percent in freight volumes and said that higher demand would continue.</p><a href='/tables/{i}'></a></div>"
    )).collect::<String>();
    let body = format!("<section><div>{research}</div></section>");
    let doc = page(&lead, &body, OPEN);
    let out = parse_with_url(&doc, URL, "en");
    assert!(out.text.contains("rise of 11 percent"), "{}", out.text);
}

#[test]
fn anchors_or_query_variations_on_one_path_are_not_independent_stories() {
    let finding =
        "The local rail investment will reduce the journey by fifteen minutes in district";
    for prefix in ["/analysis?tab=", "/analysis#", "#section", "?page="] {
        let doc = page(
            &story(OPEN, CLOSE),
            &cards(finding, 45, false).replace("/local/", prefix),
            OPEN,
        );
        let out = parse_with_url(&doc, URL, "en");
        assert!(out.text.contains(&format!("{finding} 44")), "{prefix}");
    }
}
