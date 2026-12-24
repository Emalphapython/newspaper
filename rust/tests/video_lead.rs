use emalpha_newspaper::parse;

#[test]
fn video_only_body_keeps_its_visible_lead_over_unrelated_briefs() {
    let lead = "Bond payments come due this month. Businesses face a test of how quickly they can adapt to the changes.";
    let brief = "The government is looking at ways to help the people in the area who are waiting for the next stage of the project.";
    let html = format!("<div class='article-layout'><main><h4 data-field='sapo'>{lead}</h4><div data-field='body'><figure><video src='episode.mp4'></video></figure></div></main></div><section><p>{brief}</p><p>{brief}</p></section>");
    assert_eq!(parse(&html, "en").text, lead);
    assert!(!parse(&html.replace("<h4", "<h4 hidden"), "en")
        .text
        .contains(lead));
    let transcript = "The first of the payments will be due at the end of this week and the others will be due by the end of the month.";
    let full = html.replace(
        "</figure>",
        &format!("</figure>{}", format!("<p>{transcript}</p>").repeat(5)),
    );
    assert!(parse(&full, "en").text.contains(transcript));
}
