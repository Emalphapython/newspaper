use emalpha_newspaper::parse;
const BODY:&str="Officials reported strong quarterly performance on Wednesday after the municipal budget was approved.";
#[test]
fn published_disclosure() {
    let page=format!("<div class='text'><p>{BODY}</p><p>{BODY} Next week they will gather again to discuss the report.</p><p>（作者為群益優選非投等債ETF（00953B）經理人）</p><p><a href='/news'>Click to subscribe for more articles about investment and money.</a></p></div>");
    assert!(parse(&page, "zh").text.contains("00953B"));
}
#[test]
fn bid_contact() {
    let page=format!("<div><p>Bid Description: {BODY}</p><p><strong>Opening Date:</strong> Tuesday, 3 Nov 2026<br><strong>Closing Date:</strong> Monday, 30 Nov 2026 11:00AM</p><br><p><strong>Enquiries/Contact Person:</strong> Jackie Smith<br>Email : <a href='mailto:jack@example.org'>jack@example.org</a><br>Tel : <a href='tel:0118059661'>011-805-9661</a></p><br><p>Briefing Session: Yes<br>Compulsory Briefing: NO<br>Date: Thursday, 12 November 2026 - 11:00<br>Venue: Virtual</p><br><p>Special Conditions: N/A</p></div>");
    let s = parse(&page, "en").text;
    assert!(
        s.contains("Jackie Smith")
            && s.contains("011-805-9661")
            && s.contains("Special Conditions"),
        "{s}"
    );
}
#[test]
fn legal_contact() {
    let page=format!("<section><p>{BODY}</p><ul><li><strong>Legal name:</strong> Example Company operating in Africa</li><li><strong>Registration number:</strong> 2024/257622/07</li><li><strong>Telephone:</strong> <a href='tel:0118059661'>011-805-9661</a></li><li><strong>Email:</strong> <a href='mailto:jack@example.org'>jack@example.org</a></li><li><strong>Address for service:</strong> 22 Northern Street, South Africa</li></ul><p>{BODY}</p></section>");
    let s = parse(&page, "en").text;
    assert!(
        s.contains("jack@example.org") && s.contains("011-805-9661"),
        "{s}"
    );
}
#[test]
fn lead_photo() {
    let caption="Officials in the state capital present their figures to residents on the morning of July 15, 2026. They pledged to release a complete report several months ahead of the election. (Alex Smith/City News)";
    let page=format!("<article><div><figure><img alt='{caption}'><div><div><figcaption><strong><span>{caption}</span></strong></figcaption></div></div></figure></div><div><p>By ANITA WILLIAMS and JAMES LEE</p><p>{BODY}</p><p>{BODY}</p></div></article>");
    let s = parse(&page, "en").text;
    assert!(s.contains("July 15"), "{s}");
    for bad in [
        page.replace("<figcaption>", "<figcaption class='subscriber-only'>"),
        page.replace("alt='Officials", "alt='Others"),
        page.replace("By ANITA", "Written by ANITA"),
    ] {
        assert!(!parse(&bad, "en").text.contains("July 15"));
    }
    assert!(
        !parse(&page.replace("<figcaption>", "<figcaption hidden>"), "en")
            .text
            .contains("July 15")
    );
}

#[test]
fn related_contact_cannot_overwrite_the_reported_company() {
    let page=format!("<article><p>{BODY}</p><p>Legal name: First Company, Registration number: 123, Registered office: London.</p></article><div class='related'><ul><li><b>Registration number:</b> 456</li><li><b>Email:</b> second@example.com</li><li><b>Registered office:</b> Bristol.</li></ul></div>");
    let s = parse(&page, "en").text;
    assert!(
        s.contains("Registration number: 123, Registered office: London.")
            && !s.contains("second@example.com"),
        "{s}"
    );
}
