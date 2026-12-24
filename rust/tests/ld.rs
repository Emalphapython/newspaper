use emalpha_newspaper::parse;
const STORY:&str = "The city council met on Monday to discuss the future of the library. The mayor said the work would begin in the spring.";
fn page(data: &str) -> String {
    format!(
        r#"<title>Library plans approved</title><script type="application/ld+json">{data}</script>"#
    )
}
fn news(body: &str) -> String {
    format!(
        r#"{{"@type":"NewsArticle","headline":"Library plans approved","articleBody":"{body}"}}"#
    )
}
#[test]
fn structured_body_only_when_empty() {
    let story = news(STORY);
    assert_eq!(parse(&page(&story), "en").text, STORY);
    let html = news(&format!(
        "<p>{STORY}</p><p>The library will open to the public in the fall.</p>"
    ));
    assert_eq!(
        parse(&page(&format!(r#"{{"@graph":[{html}]}}"#)), "en").text,
        format!("{STORY}\n\nThe library will open to the public in the fall.")
    );
    let dom = "The main story opens with the latest news from the city.";
    assert_eq!(
        parse(
            &format!("{}<article><p>{dom}</p></article>", page(&story)),
            "en"
        )
        .text,
        dom
    );
}
#[test]
fn ignore_ambiguous_or_invalid_structured_data() {
    let story = news(STORY);
    for bad in [
        story.replace("approved", "delayed"),
        story.replace("NewsArticle", "Comment"),
        story.replace(
            "NewsArticle\"",
            "NewsArticle\",\"isAccessibleForFree\":false",
        ),
        format!(
            "[{story},{}]",
            news("A different report from the city council.")
        ),
        format!("{story}; alert()"),
        news(&"x".repeat(262144)),
        news("..."),
    ] {
        assert_eq!(parse(&page(&bad), "en").text, "");
    }
}

#[test]
fn structured_headlines_survive_display_title_cleanup() {
    let story = news(STORY);
    let shell = |head: &str, data: &str| {
        format!(
            r#"<head>{head}<title>Other display title</title><script type="application/ld+json">{data}</script></head>"#
        )
    };
    let og = r#"<meta property="og:title" content="Library plans approved">"#;
    assert_eq!(parse(&shell(og, &story), "en").text, STORY);
    let branded = format!("<title>Library plans approved | City News</title>{og}");
    let full = story.replace("approved", "approved | City News");
    assert_eq!(parse(&shell(&branded, &full), "en").text, STORY);
    for bad in [
        shell(og, &story.replace("approved", "approved later")),
        shell(
            og,
            &format!("[{story},{}]", story.replace("approved", "delayed")),
        ),
        shell(
            og,
            &story.replace(
                "NewsArticle\"",
                "NewsArticle\",\"isAccessibleForFree\":false",
            ),
        ),
        shell(
            &format!("{og}<meta property='og:title' content='Other'>"),
            &story,
        ),
        shell(og, &story.replace("approved", "approved | City News")),
        shell(og, &story) + "<div class='paywall'></div>",
    ] {
        assert_eq!(parse(&bad, "en").text, "");
    }
}
