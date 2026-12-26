use emalpha_newspaper::parse;

const LEAD: &str = "The new launches target surface and underground mining equipment.";
const CARD: &str = "The programme aims to bring 200 companies into chip design by 2032, with a target of placing an Indian company among the leaders of the global industry.";
const NOTICE: &str = "Um Ihre Registrierung abzuschließen, gehen Sie in Ihr E-Mail-Postfach und folgen dem Link in der Bestätigungsmail. Danach können Sie den Artikel frei lesen.";

#[test]
fn summary_under_heading_beats_unrelated_card() {
    let html = format!(
        r#"<article><h1>Three new tyres for mining equipment</h1>
        <div><p class="vrg-summary-text">{LEAD}</p></div>
        <div class="paywalled-content"><p>Restricted report</p></div></article>
        <div><p class="excerpt">{CARD}</p><div class="read-more"><a href="/chips">READ MORE Chip design</a></div></div>"#
    );
    assert_eq!(parse(&html, "en").text, LEAD);
    assert!(!parse(
        &html.replace("<div><p class=\"vrg", "<div hidden><p class=\"vrg"),
        "en"
    )
    .text
    .contains(LEAD));
}

#[test]
fn public_lead_before_restriction_beats_registration_alert() {
    let html = format!(
        r#"<div class="doi-message alert">{NOTICE} <a href="/email">E-Mail erneut senden</a></div>
        <div><div class="paywalled-content podcast-player"></div></div><article class="content--group__advertorial"><section><p class="w-600">{LEAD}</p><div></div></section>
        <div class="paywall paywalled-content"><p>Restricted report</p></div></article>"#
    );
    assert_eq!(parse(&html, "de").text, LEAD);
    assert!(!parse(&html.replace("<section>", "<section hidden>"), "de")
        .text
        .contains(LEAD));
}
