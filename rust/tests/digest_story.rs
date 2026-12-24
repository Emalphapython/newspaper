use emalpha_newspaper::parse;
#[test]
fn ranking_requires_matching_story() {
    let page = r#"<title>Bank report</title><script id="fusion-metadata">window.Fusion=window.Fusion||{};Fusion.globalContent={"headlines":{"basic":"Bank report"},"snack":{"template_type":"RANKING","snack_ranking":{"title":"Bank report","items":[{"title":"Update","description":"The bank confirmed the event."},{"title":"Next steps","description":"A review follows."}]}}};</script>"#;
    assert!(parse(page, "en").text.contains("A review follows."));
    assert!(
        parse(&page.replace("<title>Bank report", "<title>Other"), "en")
            .text
            .is_empty()
    );
}
#[test]
fn public_digest_requires_enabled_summary() {
    let page = r#"<title>Growth report</title><script id="fusion-metadata">Fusion.globalContent={"headlines":{"basic":"Growth report"},"snack":{"template_type":"DEFAULT","snack_default":{"item":{"title":"Growth report"}},"extras":{"exibirResumo":true,"data_resume":{"resume":"Markets rose by 14 percent."}}}};</script>"#;
    let denied = page.replace(
        r#""headlines""#,
        r#""isAccessibleForFree":false,"headlines""#,
    );
    assert!(parse(&denied, "en").text.is_empty());
    assert_eq!(parse(page, "en").text, "Markets rose by 14 percent.");
    assert!(parse(&page.replace("true", "false"), "en").text.is_empty());
}
#[test]
fn login_is_not_a_report() {
    let page="<article><p>Your account has been registered, and you are now logged in.</p><p>Check your email for details.</p></article>";
    assert!(parse(page, "en").text.is_empty());
}
