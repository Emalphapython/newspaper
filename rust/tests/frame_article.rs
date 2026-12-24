use emalpha_newspaper::parse;
const COPY: &str =
    "The new leader in the district won the election by a very large margin on Sunday.";
const NOISE:&str="All subscribers can listen to the full text of the article by using this service after registration.";
#[test]
fn fixed_footer_layout_keeps_main() {
    let s=format!("<div class='footer-fixed'><main><div class='post-body'><p>{COPY}</p><p>{COPY}</p></div></main></div><div><p>{NOISE}</p></div>");
    assert!(parse(&s, "en").text.contains(COPY));
}
#[test]
fn subscriber_prompts_are_not_article_copy() {
    let s=format!("<article><div><p>{COPY}</p></div><div class='register-login-info'><p>{NOISE}</p><p>{NOISE}</p></div></article>");
    assert_eq!(parse(&s, "en").text, COPY);
}
#[test]
fn angular_public_story_matches_title() {
    let s = format!(
        r#"<h1>The election results today</h1><div><p>{NOISE}</p></div><script id="ng-state" type="application/json">{{"11":{{"b":{{"data":{{"title":"The election results today","isPaywalled":false,"body":[{{"type":"Basic.Wysiwyg.Wysiwyg","details":[{{"key":"text","value":"<p>{COPY}</p><p>{COPY}</p>"}}]}}]}}}}}}}}</script>"#
    );
    assert!(parse(&s, "en").text.contains(COPY));
    assert!(!parse(&s.replace("false", "true"), "en").text.contains(COPY));
    assert!(!parse(&s.replacen("election", "other", 1), "en")
        .text
        .contains(COPY));
}
#[test]
fn public_article_teaser_outscores_promotions() {
    let html=format!("<meta property='og:description' content='{COPY}'><article><div class='article-teaser'><p>{COPY}</p></div><div class='register-login-info'><p>{NOISE}</p><p>{NOISE}</p></div><div><p>{NOISE}</p></div></article>");
    assert_eq!(parse(&html, "en").text, COPY);
    assert!(
        !parse(&html.replace("<p>The new", "<p hidden>The new"), "en")
            .text
            .contains(COPY)
    );
}
#[test]
fn locked_state_is_never_a_public_story() {
    let h = format!(
        r#"<h1>The election results today</h1><script id="ng-state" type="application/json">{{"entry":{{"b":{{"data":{{"title":"The election results today","isPaywalled":false,"isLocked":true,"body":[{{"type":"Basic.Wysiwyg.Wysiwyg","details":[{{"key":"text","value":"<p>{COPY}</p><p>{COPY}</p>"}}]}}]}}}}}}}}</script>"#
    );
    assert!(parse(&h, "en").text.is_empty());
    let meta = format!(
        r#"<meta itemprop="isAccessibleForFree" content="false">{}"#,
        h.replace(":true", ":false")
    );
    assert!(parse(&meta, "en").text.is_empty());
}
#[test]
fn teaser_cannot_replace_an_existing_story() {
    let last = "The board will meet on Thursday to decide on the next stage of the agreement.";
    let h=format!("<meta property='og:description' content='{COPY}'><article><div class='article-teaser'><p>{COPY}</p></div><div class='register-login-info'></div><p>{last}</p><p>{last}</p></article>");
    assert!(parse(&h, "en").text.contains(last));
}
#[test]
fn a_sidebar_widget_cannot_replace_the_verified_teaser() {
    let widget = "Subscribe to the magazine and receive the latest news and detailed analysis of the financial market.";
    let html = format!("<meta property='og:description' content='{COPY}'><article><div class='article-teaser'><p>{COPY}</p></div><div class='register-login-info'></div></article><div class='widget-container'><p>{widget}</p><p>{widget}</p></div>");
    assert_eq!(parse(&html, "en").text, COPY);
}
