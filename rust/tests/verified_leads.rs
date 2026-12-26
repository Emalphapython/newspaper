use emalpha_newspaper::parse;

const LEAD: &str = "The central bank increased interest rates for the third time this year.";
const BODY: &str =
    "The council voted to raise the deposit rate by one quarter of a percentage point on Thursday.";

#[test]
fn visible_deck_before_adjacent_story() {
    for header in [
        format!("<div class='feature__header'><div><p class='paragraph--lead'>{LEAD}</p></div></div>"),
        format!("<header class='feature__intro'><div><div class='feature__excerpt'><p>{LEAD}</p></div></div></header>"),
    ] {
        let html = format!("<meta property='og:description' content='{LEAD}'><div class='feature'>{header}<div class='feature__body'><p>{BODY}</p><p>{BODY}</p></div></div>");
        assert_eq!(parse(&html,"en").text,format!("{LEAD}\n\n{BODY}\n\n{BODY}"));
        assert!(!parse(&html.replacen("<p", "<p hidden",1),"en").text.contains(LEAD));
        assert!(!parse(&html.replacen(LEAD,"Unrelated",1),"en").text.contains(LEAD));
    }
}
#[test]
fn short_public_preview_before_login_advertisement() {
    let lead = "積水ハウス不動産は、中央区新川にあるオフィスビルを取得した。";
    let html = format!("<meta property='og:description' content='{lead}'><article><div class='articleBody'><div><div><p>{lead}</p></div></div><section data-content-trackable='paywall'><h3>この記事は有料会員限定です</h3><p>Log <b>in</b> for details. {BODY}</p><p>{BODY}</p></section></div></article>");
    assert_eq!(parse(&html, "ja").text, lead);
    assert!(!parse(&html.replacen("<p>", "<p hidden>", 1), "ja")
        .text
        .contains(lead));
    assert!(!parse(&html.replacen(lead, "Other", 1), "ja")
        .text
        .contains(lead));
}
