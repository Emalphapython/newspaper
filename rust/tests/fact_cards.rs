use emalpha_newspaper::parse;

#[test]
fn inline_numeric_cards_require_public_unlinked_facts() {
    let html = r#"<div class="entry-content"><div class="content-inner">
    <p>The council has published details of the city's population and its regions after the latest census.</p>
    <p class="wp-block-paragraph">The following facts help to explain the changes in population across the city.</p>
    <style>.city-grid{display:grid}</style>
    <div class="google-auto-ads-ignore city-grid" aria-label="City data">
    <div class="city-card"><span>Residents</span><div>36,500</div><div>Measured in the census.</div></div>
    <div class="city-card"><div><span>Districts</span></div><div><span>6</span><div>Including Grussaí and Pipeiras.</div></div></div>
    </div>
    <p>The city will make further investments in roads and public transport in the coming year.</p>
    </div></div>"#;
    let text = parse(html, "en").text;
    assert!(text.contains("across the city.\n\nResidents 36,500 Measured in the census.\n\nDistricts 6 Including Grussaí and Pipeiras.\n\nThe city"),"{text}");
    let labeled = html.replace("city-card", "city-card advertisement");
    assert_eq!(parse(&labeled, "en").text, text);
    for bad in [
        html.replace("<span>6</span>", "<a href='/'>6</a>"),
        html.replace("aria-label", "hidden aria-label"),
        labeled.replace(
            "<div class=\"city-card",
            "<div data-ad-slot='local' class=\"city-card",
        ),
        html.replace("<span>6", "<span aria-hidden='true'>6"),
    ] {
        assert!(!parse(&bad, "en").text.contains("Pipeiras"));
    }
}
