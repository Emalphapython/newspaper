use emalpha_newspaper::parse;

const LEAD:&str="The council voted to offer the community a new way to pay for travel across the city on Monday.";
const EXTRA:&str="The services will be free to residents once approval from the local authorities has been obtained.";
const BODY:&str="The mayor addressed the public at the city hall after the vote and answered questions from local reporters.";

fn check_visible(page: &str, lang: &str) {
    let text = parse(page, lang).text;
    assert_eq!(text.matches(EXTRA).count(), 1, "{text}");
    assert!(text.contains(BODY), "{text}");
    for attr in [
        "hidden",
        "data-access='subscriber-only'",
        "data-access='members-only'",
        "data-access='private'",
        "data-is-premium='true'",
        "data-paid='true'",
        "data-ad-slot='42'",
        "aria-hidden='true'",
    ] {
        let blocked = page.replace(&format!(">{EXTRA}"), &format!(" {attr}>{EXTRA}"));
        let out = parse(&blocked, lang).text;
        assert!(!out.contains(EXTRA), "{attr} {out}");
    }
}

#[test]
fn adjacent_article_blocks() {
    let page=format!("<article><section class='b-article-details'><div class='article-details-text spacing'>{BODY} {BODY}</div><div class='article-details-text spacing'>{EXTRA}</div></section></article>");
    check_visible(&page, "en");
    assert!(parse(&page, "en").text.ends_with(EXTRA));
}

#[test]
fn introductory_statement_before_interview() {
    let page=format!("<main><section><h2>１ Opening statement</h2><p class='paragraph-indent'>{EXTRA}</p></section><section><h2>２ Questions</h2><p><strong>Reporter:</strong><br>{LEAD}</p><p><strong>Mayor:</strong><br>{BODY}</p><p>{BODY}</p></section></main>");
    check_visible(&page, "ja");
}

#[test]
fn caption_under_selected_lead() {
    let page=format!("<article><div class='articleHeader hasCaption'><h1>New travel plans</h1><p class='subtitle'>{LEAD}</p><div class='media'><img src='pic.png'></div><div class='caption'><figcaption itemprop='caption'>{EXTRA}</figcaption><figcaption itemprop='author'>Credit</figcaption></div></div><div class='bodytext'><p>{BODY}</p><p>{BODY}</p></div></article>");
    check_visible(&page, "en");
}
