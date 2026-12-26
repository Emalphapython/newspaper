use emalpha_newspaper::parse;

#[test]
fn visible_caption_corresponds_to_the_image_above_the_lead() {
    let caption = "The median inflation forecast for the next five years was 3.75 percent.";
    let lead = "Analysts raised their growth forecast for this year to two percent in the latest survey. They also revised their estimates of the number of new jobs that will be created next year.";
    let html = format!("<div><div><div><div><div><img alt='{caption}'><p>{caption} Credit: Staff</p></div></div></div></div><div>{lead}</div><script>const article = 'Private content';</script></div>");
    assert_eq!(
        parse(&html, "en").text,
        format!("{caption} Credit: Staff\n\n{lead}")
    );
    for negative in [
        html.replace("<p>", "<p hidden>"),
        html.replace("alt='The", "alt='Another"),
        html.replace(
            &format!("<div>{lead}"),
            &format!("<aside></aside><div>{lead}"),
        ),
    ] {
        assert_eq!(parse(&negative, "en").text, lead);
    }
}
