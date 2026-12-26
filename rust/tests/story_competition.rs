use emalpha_newspaper::parse;
const REPORT:&str="The council has approved a plan to build a new bridge across the river in the centre of the city.";
fn compete(content: &str, other: &str) -> String {
    let html =
        format!("<meta property='og:description' content='{REPORT}'><main>{content}{other}</main>");
    parse(&html, "en").text
}
fn other() -> String {
    format!("<div>{}</div>","<p>Background services across the region have been updated for the benefit of all our partners over the years.</p>".repeat(12))
}
#[test]
fn feedback_dialog_loses_to_speech() {
    let body=format!("<div id='article_content_container'><p>{REPORT}<br><br>The initial cost of the plan has been debated for many years.</p></div>");
    let widget = format!(
        "<div class='dialog dialog-article-feedback'>{}</div>",
        other()
    );
    assert!(compete(&body, &widget).contains(REPORT));
}
#[test]
fn structured_breaks_beat_ticker() {
    let body=format!("<div id='articleBody' itemprop='articleBody'><div><h2>New bridge</h2></div>{REPORT}<br><br>The bridge will open next year.</div>");
    assert!(compete(&body, &other()).contains(REPORT));
    assert!(!compete(&body.replace("id=", "hidden id="), &other()).contains(REPORT));
}
#[test]
fn verified_wire_report_beats_contact_list() {
    let story = format!("<div itemprop='articleBody'>[Wire] {REPORT}</div>");
    let contacts = "<div class='contact'><ul>
        <li>For corrections, please email our editorial team at desk@example.test.</li>
        <li>Our office is registered in the city and was established in 2021.</li>
        <li>The editor handles all requests for additional information about the paper.</li>
        <li>Copyright belongs to the publisher and all rights are reserved.</li>
        </ul></div>";
    assert_eq!(compete(&story, contacts), format!("[Wire] {REPORT}"));
    let unrelated = story.replace("[Wire]", "Unconfirmed details");
    assert!(!compete(&unrelated, contacts).contains(REPORT));
}
#[test]
fn repeated_article_lead_beats_navigation() {
    let body=format!("<article><header><div><p class='lead'>{REPORT}</p></div></header><div><p>City news: {REPORT}</p></div></article>");
    let text = compete(&body, &other());
    assert!(text.contains(REPORT), "{text}");
}
#[test]
fn numbered_prose_beats_sidebar() {
    let body=format!("<div class='prose'><p>{REPORT}</p><div class='article-corps'><h2>32 percent</h2><p>{}</p></div></div>","Investors have made a commitment to the new bridge and to improvements in the road network. ".repeat(10));
    assert!(compete(&body, &other()).contains("Investors"));
}
