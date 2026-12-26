use emalpha_newspaper::{archived_body, parse};
#[test]
fn stored_body_requires_unambiguous_identity_and_explicit_archive_reader() {
    let title = "Investment plans in the Middle East";
    let body =
        "Over three hundred million dollars have been committed to the investment plan this year.";
    let html = format!(
        r#"<title>{title}</title><script type="application/ld+json">{{"@type":"NewsArticle","headline":"{title}","isAccessibleForFree":false,"articleBody":"{body}"}}</script>"#
    );
    assert!(!parse(&html, "en").text.contains(body));
    assert_eq!(archived_body(&html, title).as_deref(), Some(body));
    assert!(archived_body(&html, "Other page").is_none());
    assert!(archived_body(&html.repeat(2), title).is_none());
    assert!(archived_body(&format!("<template>{html}</template>"), title).is_none());
}
#[test]
fn only_declared_section_is_used() {
    let html = r#"<script type="application/ld+json">{"@type":"NewsArticle","headline":"Council vote","isAccessibleForFree":false,"hasPart":{"@type":"WebPageElement","cssSelector":".details"}}</script><div class="details" style="display:none"><p>The council met on Monday.</p><p>The motion passed by five votes.</p></div><div class="details"></div>"#;
    assert_eq!(
        archived_body(html, "Council vote").unwrap(),
        "The council met on Monday.\n\nThe motion passed by five votes."
    );
    assert!(archived_body(&html.replace(".details", ".other"), "Council vote").is_none());
}

#[test]
fn section_keeps_direct_quotes_and_headings_without_treating_them_as_body_proof() {
    let page = r#"<script type="application/ld+json">{"@type":"Article","headline":"District budget","isAccessibleForFree":false,"hasPart":{"@type":"WebPageElement","cssSelector":".details"}}</script><section class="details"><p>The budget was approved.</p><h2>Reaction</h2><blockquote><p>The council welcomed the result.</p></blockquote><p>The tax rate stays unchanged.</p></section>"#;
    assert_eq!(archived_body(page,"District budget").unwrap(),"The budget was approved.\n\nReaction\n\nThe council welcomed the result.\n\nThe tax rate stays unchanged.");
    assert!(archived_body(
        &page.replace("<p>The budget was approved.</p>", ""),
        "District budget"
    )
    .is_none());
}

#[test]
fn competing_sections_cannot_supply_the_wrong_story() {
    let schema = r#"<script type="application/ld+json">{"@type":"Article","headline":"Council vote","isAccessibleForFree":false,"hasPart":{"@type":"WebPageElement","cssSelector":".details"}}</script>"#;
    let other="<article><h1>Different story</h1><div class=details><p>Other A.</p><p>Other B.</p></div></article>";
    for lead in ["", "<div class=details><p>Only lead.</p></div>"] {
        assert_eq!(
            archived_body(&format!("{schema}{lead}{other}"), "Council vote"),
            None
        );
    }
    let promo="<div class=details><div class=bodyPreviewCut-x><aside><p>Promo A.</p><p>Promo B.</p></aside></div></div>";
    assert_eq!(
        archived_body(&format!("{schema}{promo}"), "Council vote"),
        None
    );
}
#[test]
fn article_type_arrays_also_count_toward_ambiguity() {
    let html = r#"<script type="application/ld+json">[{"@type":["NewsArticle","Article"],"headline":"Daily briefing","articleBody":"Today"},{"@type":"Article","headline":"Daily briefing","articleBody":"Yesterday"}]</script>"#;
    assert_eq!(archived_body(html, "Daily briefing"), None);
}

#[test]
fn a_single_preview_article_must_match_the_saved_headline() {
    let schema = r#"<script type="application/ld+json">{"@type":"NewsArticle","headline":"Council vote","isAccessibleForFree":false,"hasPart":{"@type":"WebPageElement","cssSelector":".details"}}</script>"#;
    let story="<article><h1>Council vote</h1><div class=bodyPreviewCut-x><span><p>Voting began.</p><p>The motion passed.</p></span></div></article>";
    let page = format!("{schema}<div class=details>{story}</div>");
    assert_eq!(
        archived_body(&page, "Council vote").as_deref(),
        Some("Voting began.\n\nThe motion passed.")
    );
    assert_eq!(
        archived_body(
            &page.replace("<h1>Council vote", "<h1>Other news"),
            "Council vote"
        ),
        None
    );
    assert_eq!(
        archived_body(&page.replace(story, &story.repeat(2)), "Council vote"),
        None
    );
}
