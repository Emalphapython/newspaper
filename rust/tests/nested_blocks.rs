use emalpha_newspaper::parse;
#[test]
fn nested_text_blocks_stay_together() {
    let lead = "On Monday the council met to review the plans to replace the bridge.";
    let close = "The vote was postponed until the end of the summer.";
    let body = "The mayor presented the report to the members of the council on Friday and the members of the committee voted in favor of the proposal. ".repeat(8);
    let section = |s: &str| {
        format!("<div class='article__block' data-type='text'><div class='article__text'><p>{s}</p></div></div>")
    };
    let page = format!("<div class='type-post'><div class='entry-content'><div class='article__block' data-type='text'><div class='article__text'><p>{lead}</p>{}</div></div><div class='rmp-widgets-container'><p>Other news from the city and the county on Monday.</p></div>{}</div></div>",section(&body),section(close));
    assert_eq!(
        parse(&page, "en").text,
        format!("{lead}\n\n{}\n\n{close}", body.trim())
    );
}

#[test]
fn main_news_column_can_be_labeled_sidebar() {
    let prose = "The mayor presented the report to the members of the council on Friday and the members of the committee voted in favor of the proposal.";
    let page = format!(
        "<main><div class='main-body-part main-content sidebar'>
             <div class='story-section'><div><div class='news-description'><p>{prose}</p></div></div></div>
         </div><div class='sidebar'><p>The other stories of the week are here along with videos of the previous meeting.</p></div></main>"
    );
    assert_eq!(parse(&page, "en").text, prose);
}
