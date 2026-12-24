use emalpha_newspaper::parse;
const TITLE: &str = "Bank lowers its rates on Monday";
const A: &str = "The central bank has lowered its benchmark rate by half a point to three percent.";
const B: &str = "The change will take effect in the first quarter and affect all new loans.";
const DISTRACTOR: &str =
    "A much longer article about local baseball leads the rest of this week's news.";
fn page(lead: &str) -> String {
    format!(
        r#"<meta property="og:type" content="article"><meta property="og:title" content="{TITLE}"><main>{lead}<section><h1>A very long and entirely different story about baseball</h1><article>{}</article></section></main>"#,
        format!("<p>{DISTRACTOR}</p>").repeat(12)
    )
}
#[test]
fn metadata_picks_the_story_even_if_its_headline_is_outside_the_article() {
    let lead = format!(
        "<div><header><h1>{TITLE}</h1></header><article><p>{A}</p><p>{B}</p></article></div>"
    );
    let story = parse(&page(&lead), "en");
    assert_eq!(story.text, format!("{A}\n\n{B}"));
    assert_eq!(story.title, TITLE);
}
#[test]
fn disclosure_after_story_does_not_outscore_headline_and_body() {
    let lead = format!(
        "<article><header><h1>{TITLE}</h1></header><div><p>{A}</p><p>{B}</p></div></article>"
    );
    let html = page(&lead)
        .replace("<article><p>A much", "<div><p>A much")
        .replace("</article></section>", "</div></section>");
    assert_eq!(parse(&html, "en").text, format!("{A}\n\n{B}"));
}
#[test]
fn uncorroborated_teasers_and_hidden_headlines_do_not_override_scores() {
    for h in [
        format!("<h1 hidden>{TITLE}</h1>"),
        "<h1>Another story from earlier today</h1>".into(),
    ] {
        let teaser = format!("<article>{h}<p>{A}</p><p>{B}</p></article>");
        assert!(parse(&page(&teaser), "en").text.contains(DISTRACTOR));
    }
}
#[test]
fn one_heading_does_not_make_a_related_card_the_body() {
    let lead = format!("<div><h1>{TITLE}</h1><div class='article-body'>{}</div><article><h2>Sports</h2><p>{A}</p><p>{B}</p></article></div>",format!("<p>{DISTRACTOR}</p>").repeat(6));
    let html = page(&lead).split("<section>").next().unwrap().to_owned();
    assert!(parse(&html, "en").text.contains(DISTRACTOR));
}
#[test]
fn legal_notice_after_the_only_story_is_excluded() {
    let lead = format!("<article><h1>{TITLE}</h1><p>{A}</p><p>{B}</p></article>");
    let html = page(&lead)
        .replace(
            "<section><h1>A very long and entirely different story about baseball</h1><article>",
            "<section><div class='legal-content'>",
        )
        .replace("</article></section>", "</div></section>");
    assert_eq!(parse(&html, "en").text, format!("{A}\n\n{B}"));
}
