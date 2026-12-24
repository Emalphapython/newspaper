use emalpha_newspaper::parse;

#[test]
fn include_earlier_and_later_story_sections_across_ad_breaks() {
    let lead = "The bridge opened on Monday in the north of the city.";
    let detail = concat!(
        "The mayor said the bridge would allow quicker access to the station from the town. ",
        "After two years of delays, the cost of the bridge rose to a total of $50 million. ",
        "A new bus route will run from the city to the station by the end of the year. ",
        "Most of the money for the project came from the state and the rest from the city."
    );
    let close = "The path for pedestrians will open at the end of the month.";
    let segment = |n, s| {
        format!("<div id='paragraph-{n}' class='content-detail' data-news-content='company'><p>{s}</p></div>")
    };
    let page = format!(
        "<div id='paragraph'>{}
         <div class='ad'><p>Sign up for our weekly newsletter.</p></div>{}
         <div class='content-detail'><p>Other news from the city and the county on Monday.</p></div>{}</div>",
        segment(1, lead), segment(2, detail), segment(2, close)
    );
    assert_eq!(
        parse(&page, "en").text,
        format!("{lead}\n\n{detail}\n\n{close}")
    );
}
