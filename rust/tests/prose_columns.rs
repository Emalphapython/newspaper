use emalpha_newspaper::parse;
const A: &str="The council voted to sell its site for one million dollars to local housing developers on Tuesday morning.";
const B: &str="The proceeds will be invested in a large training facility for young doctors in the northern district.";
#[test]
fn signup_block_does_not_replace_public_intro() {
    let html=format!("<article><div><p>{A}</p><div class=restrictblock-wrapper><div class=soft-paywall><p>{B}</p><p>{B}</p></div><p>{B}</p></div></div></article>");
    assert_eq!(parse(&html, "en").text, A);
}
#[test]
fn content_sections_around_promotion_are_not_promotions() {
    let html=format!("<main><article itemprop=articleBody><section id='story-content-before-promo' class='body-copy'><p>{A}</p></section><section id='promo'><p>Free gift!</p></section><section id='story-content-after-promo' class='body-copy'><p>{B}</p></section></article></main>");
    let v = parse(&html, "en").text;
    assert_eq!(v, format!("{A}\n\n{B}"));
    assert!(
        !parse(&html.replace("story-content", "related-content"), "en")
            .text
            .contains(A)
    );
}
#[test]
fn linked_teasers_do_not_veto_completed_article() {
    let html = format!(
        r#"<meta property="og:type" content="article"><body><div><p>The local school held its annual festival yesterday in the city center.</p></div><a href="/other"><article><p>The local school held its annual festival yesterday in the city center.</p></article></a><!--$?--><template id="B:1"></template><!--/$--><div hidden id="S:2"><article><p>{A}</p><p>{B}</p></article></div><script>$RC("B:1","S:2")</script>"#
    );
    assert!(parse(&html, "en").text.contains(A));
}
#[test]
fn section_lists_between_paragraphs_are_preserved() {
    let x="Independent research on this project has documented a need for considerable investment during the next five years.";
    let html=format!("<main><div><section id='report-content-before-promo'><p>{A}</p><ul><li><p>{x}</p></li></ul></section><section id='promo'>Promotion</section><section id='report-content-after-promo'><p>{B}</p><p>{B}</p><p>{B}</p><p>{B}</p><p>{B}</p></section></div></main>");
    assert!(parse(&html, "en").text.contains(x));
}
