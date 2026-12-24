use emalpha_newspaper::parse;

fn layout(slot: &str) -> String {
    let lead =
        "The port was closed on Wednesday after the coast guard issued a warning to all vessels.";
    let end =
        "Transport officials will meet on Monday to review the results and plan their next steps.";
    format!(
        r#"<h1>The port closure</h1><section class="Article_storyContent__abc">
    <div style="display:contents"><p>{lead}</p><p>The storm is expected to move away from the coast on Friday.</p></div>
    <div class="AdSlot_container__abc" data-ad-state="loaded">{slot}</div>
    <div style="display:contents"><p>Freight traffic has already been redirected to other ports in the region.</p><p>{end}</p></div>
    </section>"#
    )
}
#[test]
fn both_halves_survive_an_ad_break() {
    for slot in [
        "",
        "<p>The best investment today is to buy our products while the offer lasts.</p>",
    ] {
        let text = parse(&layout(slot), "en").text;
        assert!(text.starts_with("The port was closed"), "{text}");
        assert!(text.ends_with("next steps."), "{text}");
        assert!(!text.contains("investment"));
    }
}
#[test]
fn do_not_reintroduce_restricted_text() {
    let page = layout("").replace("<div style=", "<div hidden style=");
    assert!(!parse(&page, "en").text.contains("port was closed"));
}
