use emalpha_newspaper::archived_body;
#[test]
fn archived_copy_requires_a_unique_matching_public_prefix() {
    let intro =
        "The board was scheduled to vote in early October after the annual budget meeting. "
            .repeat(6);
    let end = "Members chose to hold a second vote on Friday after the final budget discussion."
        .repeat(5);
    let schema = r#"<script type="application/ld+json">{"@type":"Article","headline":"Council vote on the budget","isAccessibleForFree":false,"hasPart":{"@type":"WebPageElement","isAccessibleForFree":false,"cssSelector":".details"}}</script>"#;
    let visible =
        format!("{schema}<article><h1>Council vote on the budget</h1><p>{intro}</p><p>{intro}</p></article>");
    let full = format!("{intro}{intro}{end}");
    let copy = format!("<div hidden class='reader-article-content hidden'>{full}</div>");
    let html = format!("{visible}{copy}");
    assert_eq!(
        archived_body(&html, "Council vote on the budget").unwrap(),
        full.split_whitespace().collect::<Vec<_>>().join(" ")
    );
    assert!(archived_body(
        &format!("{visible}{copy}{copy}"),
        "Council vote on the budget"
    )
    .is_none());
    assert!(archived_body(
        &format!("{visible}{}", copy.replace("annual", "monthly")),
        "Council vote on the budget"
    )
    .is_none());
    assert!(archived_body(
        &html.replace("reader-article-content", "reader-ad"),
        "Council vote on the budget"
    )
    .is_none());
}
