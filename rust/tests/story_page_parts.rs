use emalpha_newspaper::parse;

const FIRST: &str = "The board opened a new school in the north of the city on Monday.";
const LAST: &str =
    "The school will provide free breakfast and lunch for every child in the district.";
const OTHER: &str = "The mayor went to the station to take the train to the capital on Tuesday.";

#[test]
fn k2_item_excludes_latest_news_module() {
    let cards = format!("<li><div class='moduleItemIntrotext'><p>{OTHER}</p></div></li>").repeat(8);
    let html = format!("<div class='itemView'><div class='itemBody'><div class='itemImageBlock'>{OTHER}</div><div class='itemIntroText'><p>{FIRST}</p></div><div class='itemFullText'><p>{LAST}</p></div><div class='itemContentFooter'>Revised Thursday</div></div></div><div class='k2ItemsBlock'><ul>{cards}</ul></div>");
    assert_eq!(parse(&html, "en").text, format!("{FIRST}\n\n{LAST}"));
}

#[test]
fn numbered_details_outweigh_summary() {
    let summary = format!("<li>{OTHER}</li>").repeat(3);
    let html = format!("<h1>A new school</h1><div class='detail'><div id='scrollto'><div class='keypoint-lists'><ul>{summary}</ul></div></div><div id='paragraph-1'><div class='content-detail'><p>{FIRST}</p></div></div><div class='video-related'><p>{OTHER}</p></div><div id='paragraph-2'><div class='content-detail'><p>{LAST}</p></div></div></div>");
    assert_eq!(parse(&html, "en").text, format!("{FIRST}\n\n{LAST}"));
}

#[test]
fn split_pages_share_only_the_matching_article_id() {
    let part = |id: &str, text: &str| {
        format!("<div><article class='tmd-articleDetailContent' id='{id}'><div class='cntTp-pages tmd-articleDetailContent__body'><div class='tmd-articleDetailContent__paging'><p>{text}</p></div></div></article></div>")
    };
    let html = [
        part("story-1", FIRST),
        part("story-1", LAST),
        part("story-2", OTHER),
    ]
    .concat();
    assert_eq!(parse(&html, "en").text, format!("{FIRST}\n\n{LAST}"));
}

#[test]
fn blog_wrapper_includes_story_and_excludes_comment_thread_and_popup() {
    let extra = format!("<p>{OTHER}</p>").repeat(6);
    let html = format!("<div class='affiliate-ribbon'>{OTHER}</div><div class='em-single-page-comment single-blog-details'><div class='single-blog-content'><p>{FIRST}</p><p>{LAST}</p></div><div class='comments'>{extra}</div></div><div class='pum-overlay'>{extra}</div>");
    assert_eq!(parse(&html, "en").text, format!("{FIRST}\n\n{LAST}"));
}
