use emalpha_newspaper::parse;

const LEAD: &str =
    "Wednesday brought stable borrowing costs, unchanged interest rates and steady deposit yields.";
const BODY: &str =
    "The president said that the bank was ready to raise rates if inflation went above the target.";
const END: &str = "The members of the committee will meet again at the end of the year to discuss the new figures.";

#[test]
fn social_description_confirms_visible_sibling_prose() {
    for intro in [
        format!("<div class=lead>{LEAD}</div>"),
        format!("<div class=desc><p>{LEAD}</p></div><div><img></div>"),
    ] {
        let html = format!("<meta property='og:description' content='{LEAD}'><article>{intro}<div class='desc text'><p>{BODY}</p><p>{END}</p></div></article>");
        assert_eq!(
            parse(&html, "en").text,
            format!("{LEAD}\n\n{BODY}\n\n{END}")
        );
    }
}

#[test]
fn opening_section_before_an_ad() {
    let html = format!("<meta property='og:description' content='{LEAD}'><article><div><div><p>{LEAD}</p><p>Starting in January.</p></div><div><div id=ad></div></div><div><p>{BODY}</p><p>{END}</p><p>{BODY}</p></div></div></article>");
    assert_eq!(
        parse(&html, "en").text,
        format!("{LEAD}\n\nStarting in January.\n\n{BODY}\n\n{END}\n\n{BODY}")
    );
}

#[test]
fn inline_info_box_keeps_its_factual_title() {
    let html = format!("<article><section><p>{BODY}</p><div type=infobox><div><div><p>The bank was rescued before</p></div></div></div><p>{END}</p></section></article>");
    assert_eq!(
        parse(&html, "en").text,
        format!("{BODY}\n\nThe bank was rescued before\n\n{END}")
    );
    assert_eq!(
        parse(&html.replace("type=infobox", "type=widget"), "en").text,
        format!("{BODY}\n\n{END}")
    );
}

#[test]
fn cover_image_citation_can_date_the_event() {
    let caption = "東京ドームの外観。三井不動産は2021年1月に同社を子会社化した（Photo：写真AC）";
    let html = format!("<div class=article><div class=article_image><img><section class=reference><p><cite>{caption}</cite></p></section></div><div></div><div class=article_body><p>{BODY}</p><p>{END}</p></div></div>");
    assert_eq!(
        parse(&html, "en").text,
        format!("{caption}\n\n{BODY}\n\n{END}")
    );
}
