use emalpha_newspaper::parse;
const FIRST:&str="The bridge will reopen for the first time in three years after workers finished painting its towers on Monday.";
const SECOND:&str="Traffic will resume in both directions at the weekend and the first bus will leave the station shortly after dawn.";

#[test]
fn long_single_paragraph_needs_article_metadata_and_layout() {
    let text = format!("{FIRST} {SECOND}").repeat(4);
    let html = format!(
        r#"<meta property="og:type" content="article"><div class="with-sticky-social"><h1>Bridge repairs are complete</h1><article><p>{text}</p></article></div>"#
    );
    assert_eq!(parse(&html, "en").text, text);
    for weak in [
        html.replace("og:type", "og:title"),
        html.replace("<h1>", "<h1 hidden>"),
        html.replace("h1", "span"),
        html.replace(&text, FIRST),
        html.replace("<p>", "<p hidden>"),
        html.replace("with-sticky-social", "with-sticky-social sidebar"),
        html.replace("with-sticky-social", "with-sticky-social paywall"),
    ] {
        assert!(parse(&weak, "en").text.is_empty());
    }
}
#[test]
fn page_settings_and_post_caption_with_editor() {
    let text = format!("{FIRST}\n\n{SECOND}");
    {
        let settings = "inner_wrapper hide-on-mobile-menu has-sidebar";
        let html = format!(
            r#"<div class="{settings}"><article><p>{FIRST}</p><p>{SECOND}</p></article></div>"#
        );
        assert_eq!(parse(&html, "en").text, text);
        assert!(parse(
            &html.replace(settings, &format!("sidebar {settings}")),
            "en"
        )
        .text
        .is_empty());
    }
    let html = format!(
        r#"<article><div class="post-caption"><h1>Bridge reopens after repairs</h1><div class="post-entry"><p>{FIRST}</p><p>{SECOND}</p></div></div></article>"#
    );
    assert_eq!(parse(&html, "en").text, text);
    for weak in [
        html.replace("h1", "span"),
        html.replace("post-entry", "credit"),
        html.replace("post-caption", "post-caption related"),
        html.replace("article", "aside"),
    ] {
        assert!(parse(&weak, "en").text.is_empty());
    }
}

#[test]
fn navigation_labels_can_name_a_full_page() {
    let editor = format!("<h1>The bridge reopens</h1><div class='article-content editorContent'><h5>{FIRST}</h5><h5>{SECOND}</h5></div>");
    let nav = "<nav><a>Recent updates</a></nav>";
    for html in [
        format!("<div class='navigation'>{nav}<div class='landing-content'>{editor}</div></div>"),
        format!("<div class='responsive-menu-page-wrapper'>{nav}<main role='main'>{editor}</main></div>"),
    ] {
        assert_eq!(parse(&html,"en").text,format!("{FIRST}\n\n{SECOND}"));
        for bad in [html.replace("h1","span"),html.replace("<div class=", "<div aria-hidden=true class="),html.replace("<div class=", "<div role='navigation' class=")]{
            assert!(parse(&bad,"en").text.is_empty());
        }
    }
}
