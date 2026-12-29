use emalpha_newspaper::parse;

#[test]
fn keep_prose_across_wrapped_sections_of_one_article() {
    let lead = "The morning will bring steady rain to much of the northern coast.";
    let night = "Overnight the rain will turn to snow as temperatures fall.";
    let end = "The forecast for tomorrow calls for light rain and fog.";
    let section = |s| {
        format!("<section><section><div><div class='styles_prose__other'><p>{s}</p></div></div></section><div class='ad'><p>Ignore this advertisement.</p></div></section>")
    };
    let html = format!("<article class='styles_content__root'><div class='styles_prose__lead'><p>{lead}</p></div>{}<div class='styles_caption__photo'><p>A caption for the picture of the town.</p></div>{}</article><article class='styles_content__next'>{}</article>", section(night), section(end), section("A separate story about the city council and local schools."));
    let text = parse(&html, "en").text;
    assert!(!text.contains("A separate story") && !text.contains("caption"));
    assert_eq!(
        text.replace("\n\nIgnore this advertisement.", ""),
        format!("{lead}\n\n{night}\n\n{end}")
    );
    let slot = html.replace("class='ad'", "class='ad' data-ad-slot='inline'");
    assert_eq!(
        parse(&slot, "en").text,
        format!("{lead}\n\n{night}\n\n{end}")
    );
}
