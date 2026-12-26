use emalpha_newspaper::parse;

#[test]
fn cited_table_notes_before_story_sections() {
    let intro = "The following prices were calculated using the company's latest price list for its annual plans.";
    let end = "The new plans are available from the start of the year to all current customers.";
    for link in [
        "<sup><a href='#ref'>1</a></sup>",
        "<a href='/guide'>insurance guide</a>.",
    ] {
        let html = format!("<article><figure><figcaption>Plans and prices for the year ahead</figcaption><div><table><tr><td>Basic</td><td>$25</td></tr></table></div><p>Each package includes the services in the previous one. These prices were checked against the latest rates on 30 October 2026. They apply to private customers only and exclude taxes and premium services. {link}</p></figure><section><h2>Why choose a new plan?</h2><p>{intro}</p><p>{end}</p></section></article>");
        let body = parse(&html, "en").text;
        assert!(body.contains("Each package includes"), "{body}");
    }
}

#[test]
fn a_footnote_number_does_not_turn_a_table_source_into_a_chart_row() {
    let note = "The prices come from the stock pages of the two branches.";
    let p = "The firm released its review of the local market on Monday morning.";
    let html=format!("<article><section><p>{p}</p><figure><figcaption>Local markets</figcaption><div><table><tr><td>Price</td><td>$25</td></tr></table></div><p>{note}<sup><a href='#ref'>4</a></sup></p></figure><p>{p}</p></section></article>");
    assert!(parse(&html, "en").text.contains(note));
}
