use emalpha_newspaper::parse;

const A: &str = "The city council asked the mayor for an explanation of the plans for construction along the coast.";
const B: &str =
    "The regional court has issued an order for the protection of all wetlands north of the river.";
const C: &str = "The construction project has attracted the attention of more than a hundred investors from across the country.";
#[test]
fn short_date_between_section_heading_and_reporting() {
    let date = "Judgment delivered: December 11, 2026";
    let html=format!("<article><div class='entry-content'><p>{A}</p><h2>What did the court decide?</h2><div>{date}</div><p>{B}</p><p>{C}</p></div></article>");
    assert!(parse(&html, "en")
        .text
        .contains(&format!("decide?\n\n{date}\n\n{B}")));
    let labeled = html.replace("<div>", "<div class='advertisement'>");
    assert_eq!(parse(&labeled, "en").text, parse(&html, "en").text);
    for bad in [
        html.replace("<div>", "<div hidden>"),
        html.replace("<div>", "<div class='advertisement' data-ad-slot='date'>"),
    ] {
        assert!(!parse(&bad, "en").text.contains(date));
    }
}
#[test]
fn single_deeply_nested_editor_paragraph() {
    let q="Where will the waste go when the new homes are occupied? Who will pay for the expansion of the water and sanitation system serving the new residents?";
    let html=format!("<article><div class='td-post-content'><p>{A}</p><p>{B}</p><div><div><div><div><div><div><p>{q}</p></div></div></div></div></div></div><h4>Investment in the area</h4><p>{C}</p></div></article>");
    assert!(parse(&html, "en").text.contains(q));
    for bad in [
        html.replace("<div>", "<div hidden>"),
        html.replace("<div>", "<div class='related'>"),
        html.replacen("<div>", "<div><p>In other news</p>", 1),
    ] {
        assert!(!parse(&bad, "en").text.contains(q));
    }
}
#[test]
fn ownership_disclosure_precedes_follow_prompt() {
    let disclosure="Disclaimer: The owner of the company also owns a controlling interest in the publisher of this newspaper.";
    let promo="Check out our in-depth Business Coverage and visit our channels for updates on other companies.";
    let html=format!("<main><div class='article-body'><p>{A}</p><p>{B}</p><p>{C}</p><div class='note'><div>NOTE TO READERS</div><p>{disclosure}</p></div><div>Tags</div><div><p>{promo}</p></div></div></main>");
    let text = parse(&html, "en").text;
    assert!(text.contains(disclosure), "{text}");
    assert!(!text.contains(promo), "{text}");
}
