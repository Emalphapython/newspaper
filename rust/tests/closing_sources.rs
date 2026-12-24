use emalpha_newspaper::parse;

const BODY: &str="<p>The council voted to hold the workshop in the city next year.</p><p>Dozens of local residents attended the meeting to discuss the plans.</p>";
#[test]
fn linked_video_available() {
    let page=format!("<div>{BODY}<p>A <a href='https://example.org/video'>video of the planning workshop</a> is available online.</p></div>");
    assert!(parse(&page, "en").text.ends_with("is available online."));
    assert!(!parse(
        &page
            .replace("A <a", "Follow us on <a")
            .replace(" is available online.", "."),
        "en"
    )
    .text
    .contains("video"));
}
#[test]
fn dated_event_booking_source() {
    let page=format!("<div>{BODY}<p>Las entradas para Festival de Música 2027 <a href='https://www.tickets.test'>ya se encuentran disponibles a través de Tickets.test</a>.</p><div class='tags'>Next</div></div>");
    assert!(parse(&page, "es").text.contains("Tickets.test"));
    assert!(
        !parse(&page.replace("www.tickets.test", "unrelated.test"), "es")
            .text
            .contains("Tickets.test")
    );
    assert!(!parse(&page.replace("2027", "próximo"), "es")
        .text
        .contains("Tickets.test"));
}
#[test]
fn adjacent_closing_fields() {
    let page=format!("<div>{BODY}<p><b><i>Case Title: Dr. Smith v. Jones</i></b></p><p><b><i>Hearing Date: December 8, 2026</i></b></p></div>");
    assert!(parse(&page, "en").text.ends_with("December 8, 2026"));
}
