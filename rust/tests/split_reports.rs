use emalpha_newspaper::{parse, parse_with_url};

const INTRO: &str = "Officials outlined a broad reform of public education during a briefing in the capital on Tuesday.";
const DETAIL: &str = "The education minister confirmed that another eleven thousand teachers have completed the new training course.";
const CLOSING: &str =
    "The final decision about the national curriculum will be announced at the end of next month.";

fn imported_report(lead: &str, gap: &str) -> String {
    let title = "Council approves school building programme";
    let deck =
        "Lawmakers voted on changes to school funding after the first reading of the budget.";
    format!(
        r#"<meta property="og:title" content="{title}"><meta property="og:description" content="{deck}">
        <article><h1>{title}</h1><p class="story-intro">{deck}</p><figure><img src="x"></figure>
        <div class="region-article-body">{lead}{gap}<div><div class="markdown">
        <p>{INTRO}</p><p>{DETAIL}</p><p>{CLOSING}</p></div></div></div></article>"#
    )
}

#[test]
fn keep_the_public_lead_immediately_before_imported_prose() {
    let line = "The first agreement added $12 million for the school district to fund the hiring of additional instructors ahead of the next school year.";
    let lead = format!("<p><strong>{line}</strong> Plans for new school grounds were also included in the proposal.</p>");
    let body = parse(&imported_report(&lead, ""), "en").text;
    assert_eq!(body.matches(line).count(), 1, "{body}");
    let linked = format!(
        r#"<div data-url="/news/funding">{}</div>"#,
        imported_report(&lead, "")
    );
    let url = "https://local.example/news/funding";
    assert_eq!(parse_with_url(&linked, url, "en").text, body);
    for conflict in [
        format!(
            r#"<script type="application/ld+json">{{"@type":"NewsArticle","isPublic":false}}</script>{linked}"#
        ),
        format!(
            r#"<script type="application/ld+json">{{"@graph":[{{"@type":"NewsArticle","deletedAt":"2026-05-01"}}]}}</script>{linked}"#
        ),
        linked.replace("/news/funding", "/news/other"),
        linked.replace("/news/funding", "//other.example/news/funding"),
        format!("<base href='https://other.example/'>{linked}"),
        linked.replace("<strong>", "<strong data-private='true'>"),
        linked.replace("<strong>", "<strong data-status='draft'>"),
        linked.replace(
            "class=\"markdown\"",
            "class=\"markdown\" data-article-id=\"other\"",
        ),
    ] {
        assert!(
            !parse_with_url(&conflict, url, "en").text.contains(line),
            "{conflict}"
        );
    }
    let repeated = imported_report(&lead, "").replace(CLOSING, line);
    let repeated = parse(&repeated, "en").text;
    assert_eq!(repeated.matches(line).count(), 1);
    assert!(repeated.contains("Plans for new school grounds"));
    assert!(
        body.contains(&format!("proposal.\n\n{INTRO}\n\n{DETAIL}\n\n{CLOSING}")),
        "{body}"
    );
}

#[test]
fn do_not_insert_offers_or_join_across_headings() {
    let line = "View our extensive directory of international education programmes and register now for a guided tour of the best schools.";
    for (attrs, gap) in [
        ("hidden", ""),
        ("data-paywall='true'", ""),
        ("class='sponsored'", ""),
        ("class='related'", ""),
        ("", "<h2>Other news</h2>"),
    ] {
        let page = imported_report(&format!("<p {attrs}>{line}</p>"), gap);
        let body = parse(&page, "en").text;
        assert!(
            body.contains(DETAIL) && !body.contains(line),
            "{attrs} {gap} {body}"
        );
    }
}

#[test]
fn longform_interview_spans_multiple_layout_blocks() {
    let block = |s: &str| {
        format!(
            r#"<div class="container-longform"><div><div><div><p>{s}</p></div></div></div></div>"#
        )
    };
    let html = format!(
        r#"<div class="longform-blocks">{}{}{} </div><div class="related"><p>Other news</p></div>"#,
        block(INTRO),
        block(DETAIL),
        block(CLOSING)
    );
    assert_eq!(
        parse(&html, "en").text,
        format!("{INTRO}\n\n{DETAIL}\n\n{CLOSING}")
    );
}

#[test]
fn repeated_markdown_sections_with_quiz() {
    let block = |s: &str| format!(r#"<div class="md"><div class="md"><p>{s}</p></div></div>"#);
    let html = format!(
        r#"<article><div class="componentsArticleContent__text"><h2>Background</h2>{}<h2>Current results</h2>{}<form><p>Test your knowledge in the daily quiz about schools around the world.</p></form><div class="md"><div class="md"><ul><li>{CLOSING}</li><li>The department will consider the new funding request as soon as the summer session ends.</li><li>Budgeting for the next year will be discussed by the panel during the regular session.</li></ul></div></div></div></article>"#,
        block(INTRO),
        block(DETAIL)
    );
    let body = parse(&html, "en").text;
    assert!(
        body.contains(INTRO)
            && body.contains(DETAIL)
            && body.contains(CLOSING)
            && !body.contains("daily quiz"),
        "{body}"
    );
}
