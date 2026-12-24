use emalpha_newspaper::parse;
use serde_json::{json, Value};

const STORY: &str = "The city council met on Monday to discuss the future of the library. The mayor said work will begin in the spring.";

fn story() -> Value {
    json!({"@type":"NewsArticle","headline":"Library plans approved","articleBody":STORY})
}

fn script(data: Value) -> String {
    format!(r#"<script type="application/ld+json">{data}</script>"#)
}

fn text(content: String) -> String {
    parse(
        &format!("<title>Library plans approved</title>{content}"),
        "en",
    )
    .text
}

#[test]
fn exact_title_still_respects_paywall() {
    assert_eq!(
        text(format!("<div class='paywall'></div>{}", script(story()))),
        ""
    );
}

#[test]
fn restricted_article_parts_block_recovery() {
    let mut data = story();
    data["hasPart"] = json!([{"isAccessibleForFree":true}]);
    assert_eq!(text(script(data.clone())), STORY);
    for flag in [json!(false), json!("False")] {
        data["hasPart"] = json!([{"isAccessibleForFree":flag}]);
        assert_eq!(text(script(data.clone())), "");
    }
}

#[test]
fn separate_access_declaration_blocks_recovery() {
    let locked = script(
        json!({"@type":"NewsArticle","headline":"Library plans approved","isAccessibleForFree":false}),
    );
    let public = script(story());
    assert_eq!(text(format!("{locked}{public}")), "");
    assert_eq!(text(format!("{public}{locked}")), "");
}

#[test]
fn template_script_is_inert() {
    let template = format!("<template>{}</template>", script(story()));
    assert_eq!(text(template.clone()), "");
    assert_eq!(text(format!("{template}{}", script(story()))), STORY);
}

#[test]
fn standalone_lock_declarations_veto_structured_recovery() {
    for lock in [r#"{"isLocked":true}"#, r#"{"accessLevel":"paid"}"#] {
        assert_eq!(
            text(format!("<script>{lock}</script>{}", script(story()))),
            ""
        );
    }
}

#[test]
fn restricted_microdata_vetoes_embedded_copy() {
    let meta = r#"<meta itemprop="isAccessibleForFree" content="false">"#;
    assert_eq!(text(format!("{meta}{}", script(story()))), "");
}

#[test]
fn paid_keywords_are_not_access_declarations() {
    let body = script(story());
    for flag in [
        r#"<script>window.isPremiumContent = "";</script>"#,
        r#"<script>{"enable-premium-articles":false}</script>"#,
        "<p><a href='/photo-premium'>Premium</a></p>",
        "<style>.paywall { color: red; }</style>",
    ] {
        assert_eq!(text(format!("{flag}{body}")), STORY, "{flag}");
    }
    for flag in [
        r#"<script>window.isPremiumContent = "true";</script>"#,
        r#"<script>{"premium":true}</script>"#,
        r#"<div class="widget paywall-article"></div>"#,
        r#"<article class="subscriber-only"></article>"#,
    ] {
        assert_eq!(text(format!("{flag}{body}")), "", "{flag}");
    }
}

#[test]
fn stylesheet_in_structured_body_cannot_displace_clean_text() {
    let mut data = story();
    data["articleBody"] = json!(format!(
        "{STORY} .box {{ color: red; }} @media (max-width: 480px) {{ .box {{color: blue;}} }}"
    ));
    assert_eq!(text(script(data.clone())), "");
    let normal = format!("{STORY} Readers can contact @media for details.");
    data["articleBody"] = json!(&normal);
    assert_eq!(text(script(data)), normal);
}
