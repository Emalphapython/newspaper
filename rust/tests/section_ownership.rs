use emalpha_newspaper::parse_with_url;

const URL: &str = "https://news.example/grants";
const TITLE: &str = "Coastal Resilience Fund opens grants for local schools";
const INTRO: &str = "The Coastal Resilience Fund reopened applications for grants on Friday after a long review of the scheme.";
const DATE: &str =
    "Schools face a deadline of May 12 to file their initial proposals with the state office.";
const SPEAKER: &str = "Evelyn Hartley said the committee voted to bring forward the payments following a series of severe storms.";
const QUOTE: &str = "“Our most urgent task is to protect pupils once the winter storms return to the area,” the chair said.";
const TERMS: &str = "The Coastal Resilience Fund now has room for an additional 45 grants for smaller campuses near the sea.";
const PAYMENT: &str = "Hartley expects each school to receive between 30,000 and 60,000 dollars in the first three months.";
const END: &str =
    "Engineers in Zürich will review the final list of recipients before publication in August.";
const DIFFERENT: &str =
    "The new railway service will begin operating in the capital in the middle of September.";

fn metadata(body: Option<&str>) -> String {
    let mut data = serde_json::json!({
        "@type":"NewsArticle","headline":TITLE,"url":URL,"isAccessibleForFree":true
    });
    if let Some(body) = body {
        data["articleBody"] = body.into();
    }
    format!(
        r#"<title>{TITLE}</title>
    <meta property="og:title" content="{TITLE}"><meta property="og:type" content="article">
    <meta property="og:url" content="{URL}/">
    <script type="application/ld+json">{data}</script>"#
    )
}
fn continuation() -> String {
    format!("<div><p>{QUOTE}</p><p>{TERMS}</p></div><div><p>{PAYMENT}</p><p>{END}</p></div>")
}
fn nested() -> String {
    let declared = format!("{QUOTE} {TERMS} {PAYMENT} {END}").replace('ü', "&uuml;");
    format!(
        r#"{}<main><article><div><h1>{TITLE}</h1><h2>{INTRO}</h2><p>{DATE}</p>
    <article property="articleBody">{}</article></div></article></main>"#,
        metadata(Some(&declared)),
        continuation()
    )
}
fn separate() -> String {
    format!(
        r#"{}<main><div class="column"><article class="primary"><h1>{TITLE}</h1>
        <div><p>{INTRO}</p><p>{DATE}</p><p>{SPEAKER}</p></div></article></div>
        <div class="break"></div>
        <div><div class="column"><article class="primary">{}</article></div></div></main>"#,
        metadata(None),
        continuation()
    )
}
fn text(doc: &str) -> String {
    parse_with_url(doc, URL, "en").text
}

#[test]
fn publisher_corroborates_visible_paragraphs_inside_a_second_article() {
    let page = nested();
    assert_eq!(
        text(&page),
        [INTRO, DATE, QUOTE, TERMS, PAYMENT, END].join("\n\n")
    );
}

#[test]
fn a_quote_continues_the_same_report_after_a_column_break() {
    let page = separate();
    let with_asides = page
        .replace("<main>", "<main><aside><h2>Most read</h2></aside>")
        .replace("</main>", "<aside><h2>Recent updates</h2></aside></main>");
    assert_eq!(text(&with_asides), text(&page));
    assert_eq!(
        text(&page),
        [INTRO, DATE, SPEAKER, QUOTE, TERMS, PAYMENT, END].join("\n\n")
    );
}

#[test]
fn reject_unrelated_or_contradictory_sections() {
    let page = nested();
    for (key, html) in [
        ("different JSON", page.replacen(TERMS, DIFFERENT, 1)),
        (
            "other visible story",
            page.replace(&format!("<p>{TERMS}</p>"), &format!("<p>{DIFFERENT}</p>")),
        ),
        (
            "other headline",
            page.replace(
                r#"property="articleBody">"#,
                r#"property="articleBody"><h2>New programme for local rail passengers</h2>"#,
            ),
        ),
        (
            "different URL",
            page.replacen(
                &format!(r#""url":"{URL}""#),
                r#""url":"https://news.example/other""#,
                1,
            ),
        ),
        (
            "unpublished",
            page.replace(
                r#""isAccessibleForFree":true"#,
                r#""isAccessibleForFree":false"#,
            ),
        ),
    ] {
        let result = text(&html);
        assert!(
            !result.contains(PAYMENT) && !result.contains(DIFFERENT),
            "{key}: {result}"
        );
    }
    let page = separate();
    for (key, html) in [
        ("unrelated quote", page.replace(PAYMENT, DIFFERENT)),
        (
            "separate main",
            page.replace(r#"<div class="break"></div>"#, "</main><main>"),
        ),
        ("same speaker alone", page.replace(TERMS, DIFFERENT)),
        (
            "new story",
            page.replace(
                &continuation(),
                &format!("<h2>Fund financing</h2>{}", continuation()),
            ),
        ),
        (
            "another post",
            page.replace(
                &continuation(),
                &format!("{}<article><p>{DIFFERENT}</p></article>", continuation()),
            ),
        ),
        (
            "independent author",
            page.replace(
                &continuation(),
                &format!(
                    "<header><a rel='author' href='/by/lee'>Lee</a></header>{}",
                    continuation()
                ),
            ),
        ),
        ("different template", page.replacen("primary", "preview", 1)),
    ] {
        let result = text(&html);
        assert!(
            result.contains(INTRO) && !result.contains(QUOTE) && !result.contains(DIFFERENT),
            "{key}: {result}"
        );
    }
}

#[test]
fn another_story_on_the_same_subject_can_quote_the_same_speaker() {
    let section = continuation();
    let page = separate();
    for prefix in [
        "<time datetime='2023-05-04'>May 4, 2023</time>",
        "<div role='heading'>An earlier announcement</div>",
        "<span itemprop='author'>Lee Parker</span>",
        "<a href='/another'>Another report</a>",
    ] {
        let result = text(&page.replace(&section, &format!("{prefix}{section}")));
        assert_eq!(result, [INTRO, DATE, SPEAKER].join("\n\n"), "{prefix}");
    }
    let quote =
        "“Our new investment opportunities are available to everyone in the community,” she said.";
    let page = page.replace(QUOTE, quote);
    assert_eq!(text(&page), [INTRO, DATE, SPEAKER].join("\n\n"));
}

#[test]
fn intervening_stories_or_sponsored_claims_prevent_the_join() {
    let page = separate();
    let boundary = r#"<div class="break"></div>"#;
    for example in [
        page.replace(
            boundary,
            "<article><a href='/archive'>Earlier report</a></article>",
        ),
        page.replace(boundary, "<h2>Other news from the region</h2>"),
        page.replace(
            &continuation(),
            &format!("<div data-href='/other'>{}</div>", continuation()),
        ),
        page.replace(
            &continuation(),
            &format!("<div data-author='Other'>{}</div>", continuation()),
        ),
        page.replace(
            PAYMENT,
            &format!("{PAYMENT}<span data-sponsored='true'>{DIFFERENT}</span>"),
        ),
    ] {
        let result = text(&example);
        assert!(
            result.contains(INTRO) && !result.contains(QUOTE) && !result.contains(DIFFERENT),
            "{result}"
        );
    }
}

#[test]
fn a_matching_subject_cannot_override_an_excluded_or_separate_panel() {
    for page in [separate(), nested()] {
        for wrapper in [
            "hidden",
            "data-access='paid'",
            "data-sponsored='true'",
            "data-article-id='other'",
            "data-ad-slot='aside'",
            "data-status='draft'",
            "data-story-url='/another'",
            "aria-hidden='true'",
            "class='related'",
            "role='complementary'",
            "aria-label='comments' class='comments'",
        ] {
            let html = page.replace(
                &continuation(),
                &format!("<div {wrapper}>{}</div>", continuation()),
            );
            let result = text(&html);
            assert!(
                result.contains(INTRO) && !result.contains(QUOTE) && !result.contains(PAYMENT),
                "{wrapper}: {result}"
            );
        }
    }
}
