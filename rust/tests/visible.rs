use emalpha_newspaper::parse;
#[test]
fn recover_short_visible_stories_without_linked_recommendations() {
    let first="The bridge will reopen for the first time in three years after workers finished painting its towers on Monday.";
    let last="Traffic will resume in both directions at the weekend and the first bus will leave the station shortly after dawn.";
    let prose = format!("<p>{first}</p><p>{last}</p>");
    let page = |attrs: &str, body: &str| {
        format!(r#"<div class="has-side-ads" {attrs}><article>{body}</article></div>"#)
    };
    assert_eq!(
        parse(&page("", &prose), "en").text,
        format!("{first}\n\n{last}")
    );
    for attrs in [
        "hidden",
        "aria-hidden=true",
        "role=navigation",
        "style='display:none'",
        "id=related",
        "id=teaser",
        "id=sidebar",
        "id=paywall",
        "id=widget",
    ] {
        assert_eq!(parse(&page(attrs, &prose), "en").text, "", "{attrs}");
    }
    for tag in ["footer", "aside", "form", "nav"] {
        assert_eq!(
            parse(&format!("<{tag}>{}</{tag}>", page("", &prose)), "en").text,
            "",
            "{tag}"
        );
    }
    for weak in [
        format!("<p>{first}</p>"),
        format!("<p>{first}</p><p><a href='/other'>{last}</a></p>"),
        format!("<p>{first}</p><p>{first}</p>"),
    ] {
        let html = page("", &weak);
        let text = parse(&html, "en").text;
        assert_eq!(
            text,
            parse(&html.replace("has-side-ads", "column"), "en").text
        );
        assert!(text.starts_with(first) && !text.contains(last));
        assert!(parse(&page("data-ad-slot='rail'", &weak), "en")
            .text
            .is_empty());
    }
}
