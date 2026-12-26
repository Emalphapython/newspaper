use emalpha_newspaper::parse;
#[test]
fn map_link_in_a_selected_event_is_context_only() {
    let link = "<p>Address: <a href='https://example.com/maps/search/West+Street'>159 West Street, Riverside</a></p>";
    let page = format!("<article><p>The team will return to the city for the first time since the tournament.</p>{link}<p>The matches will take place over the course of the following week.</p></article>");
    assert!(parse(&page, "en").text.contains("Address: 159 West Street"));
    assert!(!parse(&page.replace("/maps/search/", "/stories/"), "en")
        .text
        .contains("159 West Street"));
    assert!(parse(link, "en").text.is_empty());
}
