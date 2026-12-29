use emalpha_newspaper::parse_with_url;

const URL: &str = "https://local.example/lake";
const TITLE: &str = "Silver Lake closes after a fuel spill";
const FIRST: &str = "Silver Lake closed to all visitors on Sunday after a spill at the pier.";
const LAST: &str = "The county will move all nine fishing boats to a private landing.";
const OTHER: &str = "Farmers agree on a new seed exchange";
const RIVAL: &str =
    "Thirty farmers voted to open a seed exchange for the first time in over a decade.";
const UPDATE: &str = "Crews removed the last of the oil, and visitors can now return to the shore.";

fn story(title: &str, contents: &str, language: &str) -> String {
    let html = format!(
        "<title>{title} | County News</title><meta property='og:title' content='{title}'><body>{contents}</body>"
    );
    parse_with_url(&html, URL, language).text
}

fn rival() -> String {
    format!(
        "<article><h2>{OTHER}</h2>{}</article>",
        format!("<p>{RIVAL}</p>").repeat(6)
    )
}

fn brief() -> String {
    format!("<div><h1>{TITLE}</h1><p>{FIRST}</p><p>{LAST}</p></div>")
}

#[test]
fn each_side_of_an_offer_belongs_to_the_same_brief() {
    let side = rival();
    for copy in [
        format!("<div><p>{FIRST}</p></div><section><a href='/offers'>Save 20%</a></section><div><p>{LAST}</p></div>"),
        format!("<p>{FIRST}</p><blockquote><p>{LAST}</p></blockquote>"),
        format!("<div><p>{FIRST}<p>{LAST}</div>"),
    ] {
        let main = format!("<section><h1>{TITLE}</h1>{copy}</section>");
        for page in [format!("{main}{side}"), format!("{side}{main}")] {
            assert_eq!(story(TITLE, &page, "en"), format!("{FIRST}\n\n{LAST}"), "{page}");
        }
    }
}

#[test]
fn short_div_sentences_can_form_the_whole_report() {
    let title = "海棠镇北线客车恢复运营";
    let first = "海棠镇北线客车于本周一早上八点恢复运营。";
    let last = "镇政府表示，西门车站将继续关闭至下月底。";
    let page = format!(
        "<main><h1>{title}</h1><div>{first}</div><div>{last}</div></main>{}",
        rival()
    );
    assert_eq!(story(title, &page, "zh"), format!("{first}\n\n{last}"));
    for block in ["hidden", "data-sponsored='true'", "data-access='paid'"] {
        let denied = page.replace("<div>", &format!("<div {block}>"));
        assert!(!story(title, &denied, "zh").contains(last), "{block}");
    }
}

#[test]
fn an_opening_cannot_displace_the_continued_report() {
    let lead = brief();
    let side = rival().replace(RIVAL, UPDATE);
    for page in [
        format!(
            "{lead}{}",
            side.replace("<article>", "<article itemprop='articleBody'>")
        ),
        format!(
            "{lead}{}",
            side.replace(OTHER, "Silver Lake reopens ahead of schedule")
        ),
        format!(
            "{lead}{}",
            side.replace("</h2>", &format!("</h2><p>Updated today. {FIRST}</p>"))
        ),
        format!("{lead}{}", side.replace("<h2>", "<h2 hidden>")),
        format!("{lead}{}", side.replace(&format!("<h2>{OTHER}</h2>"), "")),
        format!(
            "{lead}{}",
            side.replace("<h2>", "<header><h2>")
                .replace("</h2>", "</h2></header>")
        ),
        lead.replace("</div>", &format!("{side}</div>")),
        // The second block is a section of the same article.
        format!(
            "<article>{lead}{}</article>",
            side.replace("article", "section")
        ),
        format!("{}{side}", lead.replace("<div>", "<div class='teaser'>")),
        format!("{}{side}", lead.replace(LAST, FIRST)),
        format!(
            "{}{side}",
            lead.replace(
                LAST,
                "Read the rest of our coverage in the Sunday edition..."
            )
        ),
        format!("{}{side}", lead.replace(TITLE, OTHER)),
        format!(
            "{}{side}",
            lead.replace("<h1>", "<h1><a href='/archive'>")
                .replace("</h1>", "</a></h1>")
        ),
    ] {
        assert!(story(TITLE, &page, "en").contains(UPDATE), "{page}");
    }
}

#[test]
fn conflicting_or_restricted_columns_are_not_recovered() {
    let side = rival();
    let lead = brief();
    for flag in [
        "hidden",
        "aria-hidden='true'",
        "style='display:none'",
        "data-access='paid'",
        "data-private='true'",
        "data-sponsored='true'",
        "data-status='draft'",
        "data-story-url='/another'",
        "data-ad-slot='banner'",
    ] {
        let page = format!("{}{side}", lead.replace("<p>", &format!("<p {flag}>")));
        assert!(!story(TITLE, &page, "en").contains(FIRST), "{flag}");
    }
    let access = r#"<script type="application/ld+json">{"@type":"NewsArticle","isAccessibleForFree":false}</script>"#;
    let page = format!("{lead}{side}{access}");
    assert!(!story(TITLE, &page, "en").contains(FIRST));
}

#[test]
fn two_small_columns_still_form_a_report_without_any_competitor() {
    let html = format!("<section><h1>{TITLE}</h1><div><p>{FIRST}</p></div><section><a href='/offers'>Save 10%</a></section><div><p>{LAST}</p></div></section>");
    assert_eq!(story(TITLE, &html, "en"), format!("{FIRST}\n\n{LAST}"));
}

#[test]
fn an_unspaced_brief_is_not_dependent_on_an_adjacent_story() {
    let title = "海棠镇北线客车恢复运营";
    let first = "海棠镇北线客车于本周一早上八点恢复运营。";
    let last = "镇政府表示，西门车站将继续关闭至下月底。";
    let page = format!("<main><h1>{title}</h1><div>{first}</div><div>{last}</div></main>");
    assert_eq!(story(title, &page, "zh"), format!("{first}\n\n{last}"));
}

#[test]
fn a_heading_without_its_own_story_should_not_split_the_report() {
    let lead = brief();
    let side = rival().replace(RIVAL, UPDATE);
    let heading = "Crews remove oil from the shore";
    let side = side.replace(OTHER, heading);
    for page in [
        format!("{lead}{}", side.replace(heading, "Current conditions")),
        format!(
            "{lead}{}",
            side.replace("</h2>", "</h2><div class='article-body'>")
                .replace("</article>", "</div></article>")
        ),
        format!("<meta property='og:description' content='{UPDATE}'>{lead}{side}"),
    ] {
        assert!(story(TITLE, &page, "en").contains(UPDATE), "{page}");
    }
    let html=format!("<title>Crews remove oil from the shore</title><meta property='og:title' content='{TITLE}'><body>{lead}{side}</body>");
    assert!(parse_with_url(&html, URL, "en").text.contains(UPDATE));
}

#[test]
fn a_second_section_can_follow_up_on_both_facts_in_the_opening() {
    let heading = "Cleanup costs and water quality";
    let cost = "County officials put cleanup costs for the spill at the pier at $42 million following a new inspection on Sunday.";
    let tests = "Inspectors said their water quality tests showed benzene levels more than 80 times the legal limit near the nine fishing boats.";
    let start = format!("<section><h1>{TITLE}</h1><p>{FIRST}</p><p>{LAST}</p></section>");
    let end = format!("<section><h2>{heading}</h2><p>{cost}</p><p>{tests}</p></section>");
    let page = format!("{start}{end}");
    assert_eq!(
        story(TITLE, &page, "en"),
        [FIRST, LAST, heading, cost, tests].join("\n\n")
    );

    // A report can refer to one of the same events without being a continuation.
    for unrelated in [
        page.replace("the nine fishing boats", "an abandoned factory"),
        page.replace("the spill at the pier", "the bridge at the harbor"),
    ] {
        assert_eq!(story(TITLE, &unrelated, "en"), format!("{FIRST}\n\n{LAST}"));
    }
    for attr in ["hidden", "data-status='draft'", "data-sponsored='true'"] {
        let withheld = page.replace("<p>Inspectors", &format!("<p {attr}>Inspectors"));
        assert!(!story(TITLE, &withheld, "en").contains(tests), "{attr}");
    }
}

#[test]
fn topic_overlap_cannot_join_another_report_to_the_opening() {
    let opening = format!("<section><h1>{TITLE}</h1><p>{FIRST}</p><p>{LAST}</p></section>");
    let linked = "<h2>Cleanup costs and water quality</h2>\
        <p>County officials put cleanup costs for the spill at the pier at $42 million following a new inspection on Sunday.</p>\
        <p>Inspectors said their water quality tests showed benzene levels more than 80 times the legal limit near the nine fishing boats.</p>";
    let patrol = "<h2>Harbor patrol sets annual budget</h2>\
        <p>The west pier closed to visitors on Sunday while the harbor patrol set its annual budget for repairs.</p>\
        <p>The county will coordinate with private companies on a new training scheme for officers starting next year.</p>";
    for (attr, other) in [
        ("data-story-url='/earlier'", linked),
        ("data-story-id='913'", linked),
        ("class='card'", linked),
        ("", patrol),
    ] {
        let page = format!("{opening}<section {attr}>{other}</section>");
        assert_eq!(
            story(TITLE, &page, "en"),
            format!("{FIRST}\n\n{LAST}"),
            "{attr}"
        );
    }
}

#[test]
fn a_follow_up_can_reverse_the_outcome_after_an_ordinary_subheading() {
    let title = "Harbor ferry service resumes after strike";
    let first = "Harbor ferry service resumed Friday after a monthlong strike by dock workers. The crews returned to the dock for the busy morning commute.";
    let last = "The union voted on the new agreement after talks with management ended at dawn.";
    let pay = "The government has agreed to pay the strikers a bonus of $7,300 each as part of the settlement.";
    let terms = "The settlement also calls for a pay increase of 15 percent over three years and a minimum of six weeks of paid leave.";
    let reversal = "A judge reversed that decision an hour later, ordering all the boats back to the pier until further notice.";
    let sections = format!("<section><h1>{title}</h1><p>{first}</p><p>{last}</p></section>\
        <section><h2>Pay increase and bonus</h2><p>{pay}</p><p>{terms}</p><p>{reversal}</p></section>");
    for html in [
        format!("<div class='article-body'>{sections}</div>"),
        sections,
    ] {
        let text = story(title, &html, "en");
        for fact in [first, last, pay, terms, reversal] {
            assert_eq!(text.matches(fact).count(), 1, "{text}");
        }
    }
}
