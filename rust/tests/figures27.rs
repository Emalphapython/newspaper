use emalpha_newspaper::parse;
const FIRST: &str =
    "The committee has published its annual report on the state of international trade.";
const LAST: &str = "The researchers expect the market to continue growing over the next decade.";

#[test]
fn restores_complete_labelled_list() {
    let page=format!("<article><p>{FIRST}</p><div><h2>Which offices will open?</h2><p>These are the offices covered by the agreement:</p><ul><li><p><strong>North:</strong> The new office opens on Friday.</p></li><li><p><strong>South:</strong> The branch will remain closed until Monday.</p></li></ul></div><p>{LAST}</p></article>");
    assert_eq!(
        parse(&page, "en")
            .text
            .matches("North: The new office")
            .count(),
        1
    );
    let labeled = page.replace("<ul>", "<ul class='ad'>");
    assert_eq!(parse(&labeled, "en").text, parse(&page, "en").text);
    assert!(!parse(
        &labeled.replace("class='ad'", "class='ad' data-ad-slot='list'"),
        "en"
    )
    .text
    .contains("North:"));
}
#[test]
fn restores_table_footnote() {
    let page=format!("<div class='ck-editor article'><p>{FIRST}</p><table><tr><td><p>Office</p></td><td><p>Price</p></td><td><p>Change</p></td></tr><tr><td><p>London</p></td><td><p>123.4</p></td><td><p>+2.8%</p></td></tr></table><div><span class='ckeCaption'>* Trading started November 11.</span></div><p>{LAST}</p></div>");
    assert_eq!(
        parse(&page, "en").text.matches("Trading started").count(),
        1,
        "{}",
        parse(&page, "en").text
    );
}
#[test]
fn restores_date_under_announcement() {
    let page=format!("<div class='postie-post'><div><p>The committee has released an announcement for the media about its planned publication</p><div><span class='strong'>For November 25, 2026</span></div></div><p>{FIRST}</p><p>{LAST}</p></div>");
    assert_eq!(parse(&page, "en").text.matches("November 25").count(), 1);
}
#[test]
fn restores_summary_over_prose() {
    let page=format!("<main><article><h1>Forecast</h1><p class='article-summary'>Trade accounted for 76% of the total.</p><div>By Peter</div><div class='prose'><p>{FIRST}</p><p>{LAST}</p></div></article></main>");
    assert_eq!(parse(&page, "en").text.matches("76%").count(), 1);
}
#[test]
fn restores_linked_sentence_before_selected_caption() {
    let page=format!("<section><p class='story-contents__font-paragraph'>{FIRST}</p><div></div><p class='story-contents__font-paragraph' itemprop='description'><a itemprop='url' href='/story'>The committee will also debate the decision to extend the rules in the capital</a>, and in the rest of the country.</p><figure><figcaption>{LAST}</figcaption></figure></section>");
    assert_eq!(
        parse(&page, "en")
            .text
            .matches("the rest of the country")
            .count(),
        1,
        "{}",
        parse(&page, "en").text
    );
}

#[test]
fn restricted_table_note_does_not_override_story() {
    for marker in [
        "class='ad' data-ad-slot='table'",
        "hidden",
        "data-access='premium'",
        "class='sponsored'",
        "inert",
    ] {
        let page=format!("<div class='ck-editor article'><p>{FIRST}</p><table><tr><td><p>London</p></td><td><p>123.4</p></td><td><p>+2.8%</p></td></tr></table><div {marker}><span class='ckeCaption'>* Trading started November 11.</span></div><p>{LAST}</p></div>");
        let body = parse(&page, "en").text;
        assert!(body.contains(FIRST) && body.contains(LAST));
        assert!(!body.contains("Trading started"), "{marker}: {body}");
    }
}
