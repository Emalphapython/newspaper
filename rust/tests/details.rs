use emalpha_newspaper::parse;
const START: &str = "The city released the list of changes to the public on Monday.";
const END: &str = "The council agreed to meet again in the summer for a vote.";
#[test]
fn retain_linked_comparison_and_closing_sentence() {
    let html=format!("<article><p>{START}</p><p>This would match <a>October's multi-year high</a>.</p><p>{END}</p><p>The committee also confirmed that the region had approved funding for <a>the construction of a second hospital in the city and a new clinic on the coast</a>.</p><p>See <a>more local stories here</a>.</p></article>");
    assert_eq!(parse(&html,"en").text,format!("{START}\n\nThis would match October's multi-year high.\n\n{END}\n\nThe committee also confirmed that the region had approved funding for the construction of a second hospital in the city and a new clinic on the coast."));
}
#[test]
fn keep_short_details_with_their_surrounding_prose() {
    let html=format!("<article><div>{START}</div><div>- Diameter: 33 mm.</div><div>The police reported that inside the ammunition they found</div><div>small pellets.</div><div>{END}<div></div>($1 = 90.7580 Indian rupees)</div></article>");
    assert_eq!(parse(&html,"en").text,format!("{START}\n\n- Diameter: 33 mm.\n\nThe police reported that inside the ammunition they found\n\nsmall pellets.\n\n{END}\n\n($1 = 90.7580 Indian rupees)"));
}
#[test]
fn keep_split_last_word() {
    let html=format!("<div><p>{START}</p><p>The region was once considered very prosperous and</p><p>غنيّ.</p></div>");
    assert!(parse(&html, "en").text.ends_with("غنيّ."));
}
#[test]
fn keep_contact_link_inside_event() {
    let html=format!("<div><p>{START}</p><ul><li><strong>　電　話：<a href='tel:000-000-0000'>000-000-0000</a></strong></li></ul><p>{END}</p></div>");
    assert!(parse(&html, "en").text.contains("000-000-0000"));
}
#[test]
fn exclude_promotional_fragments_between_complete_sentences() {
    let page=format!("<article><p>{START}</p><div>subscribe now!</div><p>Read more about <a href='/'>the other stories from across the world today</a>.</p><p>{END}</p></article>");
    assert_eq!(parse(&page, "en").text, format!("{START}\n\n{END}"));
}
