use emalpha_newspaper::parse;

#[test]
fn visible_figure_details() {
    let start = "The council published the results of the survey on Monday.";
    let quote = "The results show that the town needs new housing and better transport.";
    let desc = "The first line shows the cost of the new housing and the second shows the average distance to the nearest bus stop in each area.";
    let end = "A full report will be available in the town hall next week.";
    let html=format!("<article><section><p>{start}</p><div><div><figure><blockquote><p>{quote}</p></blockquote></figure></div></div><div><figure><figcaption>Survey results</figcaption><div><img aria-describedby='d'><div id='d'><p>{desc}<sup><a href='#ref'>2</a></sup></p></div><div hidden><p>These confidential findings are not ready for publication yet.</p></div></div></figure></div><p>{end}</p></section></article>");
    let text = parse(&html, "en").text;
    assert!(
        text.contains(quote) && text.contains(desc) && !text.contains("confidential"),
        "{text}"
    );
}
