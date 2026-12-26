use emalpha_newspaper::parse;
const A:&str="The market opened to higher prices today as the region recovered from recent flooding. Residents began to return to work.";
const B:&str="The forecast for the coming weeks shows that many more regions will see improved results by the end of the year.";
#[test]
fn numbered_guide() {
    let card = |name: &str| {
        format!("<article class='card'><h3>{name}</h3><div class='meta'><span class='chip'>Local</span></div><p>South</p><p>{name} serves seasonal food in the historic old town, including sustainable river fish on weekends.</p><a href='/more'>More</a></article>")
    };
    let page=format!("<title>Three towns — 3 restaurants</title><h1>Three towns</h1><main><p class='intro'>Discover 3 restaurants around the historic district of our beautiful city.</p><div class='grid'>{}{}{}</div></main>",card("Alpha"),card("Beta"),card("Delta"));
    let text = parse(&page, "en").text;
    assert!(
        text.contains("Alpha serves") && text.contains("Delta serves") && !text.contains("More"),
        "{text}"
    );
    let text = parse(
        &page.replace("3 restaurants</title>", "5 restaurants</title>"),
        "en",
    )
    .text;
    assert!(!(text.contains("Alpha serves") && text.contains("Delta serves")));
}
#[test]
fn report_inside_browser_warning_page() {
    let page=format!("<title>Economic report</title><meta name='description' content='{A}'><div class='modal fade'><div class='modal-body'><h4>Browser Update Recommended.</h4><p>{B}</p></div></div><div class='metadata'><div class='metadata__container'><div class='value'>Economic report</div><div><p>{A}</p></div></div></div>");
    assert_eq!(parse(&page, "en").text, A);
    assert!(
        !parse(&page.replace("<p>The market", "<p hidden>The market"), "en")
            .text
            .contains(A)
    );
}
#[test]
fn market_list_between_selected_paragraphs_survives_a_separate_table() {
    let page = format!(
        r#"<div class="elementor-widget-theme-post-content"><div class="elementor-widget-container">
        <div><p>{A}</p></div>
        <div><ul dir="ltr"><li>Tokyo grew 1%</li><li>London fell 3%</li></ul></div>
        <div><p>{B}</p></div></div></div>
        <table><tr><td>Rates</td><td>Growth</td></tr></table>"#
    );
    assert_eq!(
        parse(&page, "en").text,
        format!("{A}\n\nTokyo grew 1%\n\nLondon fell 3%\n\n{B}")
    );
}

#[test]
fn nested_summary_and_table() {
    let page=format!("<article><div class='elementor-widget-theme-post-content'><div class='elementor-widget-container'><div><p>{A}</p></div><div><h2>Key points</h2></div><div><div><ul><li><div><div><p>The market rose by 3.2% in the first quarter of the year.</p></div></div></li><li><div><div><p>More than 500 properties were sold in the city centre this year.</p></div></div></li></ul></div></div><div><h2>More data</h2></div><div><p>{B}</p></div><div><div><table><thead><tr><td>Market</td><td>Gain</td></tr></thead><tbody><tr><td>Tokyo</td><td>2.5%</td></tr></tbody></table></div></div><div><p>{A}</p></div></div></div></article>");
    let text = parse(&page, "en").text;
    assert!(text.contains("3.2%") && text.contains("2.5%"), "{text}");
}

#[test]
fn card_labels_only_once_and_no_advertising() {
    let card = |name: &str| {
        format!("<article class='card'><h3>{name}</h3><p class='meta'>{name} area</p><p>{name} serves seasonal food in the historic old town, including sustainable river fish on weekends.</p><p class='ad'>Subscribe today</p><p class='related'>Nearby hotels</p></article>")
    };
    let page=format!("<title>Three towns — 3 restaurants</title><h1>Three towns</h1><main><p class='intro'>Discover 3 restaurants around the historic district of our beautiful city.</p><div class='grid'>{}{}{}</div></main>",card("Alpha"),card("Beta"),card("Delta"));
    let t = parse(&page, "en").text;
    assert_eq!(t.matches("Beta area").count(), 1, "{t}");
    assert!(!t.contains("Subscribe today") && !t.contains("Nearby hotels"));
    assert!(t.contains("Alpha serves") && t.contains("Delta serves"));
}
