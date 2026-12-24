use emalpha_newspaper::parse;
#[test]
fn headline_in_article_header_keeps_the_quote() {
    let page = "<title>Winter news / Press</title><meta property='og:title' content='“Investment will double this&nbsp;winter”, says the director'><article><header><h1>“Investment will double this&nbsp;winter”, says the director<div></div></h1></header></article>";
    assert_eq!(
        parse(page, "en").title,
        "“Investment will double this winter”, says the director"
    );
}

#[test]
fn repeated_fields_prefer_the_confirmed_story() {
    let page = "<title>City budget vote</title><meta property='og:title' content='City budget vote'><meta property='og:description' content='The city council has approved an increase in the budget for the whole of the city in a vote this week.'>
    <div class='main has-breadcrumb'><article><h1>City budget vote</h1><div class='field--name-body' property='schema:text'><p>The city council has approved an increase in the budget for the whole of the city in a vote this week.</p><p>It was approved by a vote of eleven to four, and they said the first phase of the project would be completed by the end of the year.</p><p>The new line opens in June and will operate for the first time on the first of the month.</p></div></article></div>
    <div class='field--name-body'><p>The mission of this organization is to uphold the law and to defend the independence of the state for the benefit of the people in every city.</p><p>It is our purpose to protect the people and to be the best we can be for the nation.</p></div>";
    let text = parse(page, "en").text;
    assert!(
        text.contains("eleven to four") && !text.contains("mission"),
        "{text}"
    );
}

#[test]
fn single_section_is_not_the_full_poll() {
    let mut page = String::from("<title>The poll results</title><meta property='og:title' content='The poll results'><meta property='og:description' content='The majority of the public would like to see a new candidate.'><div class='article-detail'><h1>The poll results</h1><div class='article-lead'><p>The majority of the public would like to see a new candidate.</p></div><div class='article-body'>");
    for p in ["The survey took place last month and involved more than 2,000 people.", "The share preferring a new candidate was 66 percent of the people in the survey.", "The people who supported the largest party in the country said that they would like to see a new candidate for the job in the government, and they said that it would be good for the country to have a new leader.", "The institute has been conducting these surveys since 1983."] {
        page.push_str(&format!("<div class='paragraph-wrapper'><div class='paragraph text-paragraph'><div><p>{p}</p></div></div></div>"));
    }
    page.push_str("</div></div>");
    let text = parse(&page, "en").text;
    assert!(
        text.contains("66 percent") && text.contains("1983"),
        "{text}"
    );
}

#[test]
fn caption_in_article_header_matches_the_image() {
    let caption = "Winter infrastructure spending doubles, says director.";
    let page = format!("<article><header><h1>The funding decision</h1><div><div><img alt='{caption}'></div><p class='article__content__head_img-info'>{caption}</p></div></header><div><p>The board of directors has released a statement on the number of new sites that the company will open over the course of the next year.</p><p>The company will have to obtain permission from the government before it can begin to build the new facilities.</p></div></article>");
    let text = parse(&page, "en").text;
    assert!(
        text.starts_with(caption) && text.contains("board of directors"),
        "{text}"
    );
    let hidden = page.replace("<header>", "<header hidden>");
    assert!(!parse(&hidden, "en").text.contains(caption));
}

#[test]
fn alternate_social_wording_does_not_replace_document_headline() {
    let page = "<title>Railway bridge closed after storms / Press</title><meta property='og:title' content='City officials confirm bridge&nbsp;closure'><article><header><h1>City officials confirm bridge&nbsp;closure</h1></header></article>";
    assert_eq!(
        parse(page, "en").title,
        "Railway bridge closed after storms"
    );
}

#[test]
fn whitespace_in_attribution_does_not_change_the_title() {
    let page = "<title>Railway bridge closed after storms / Press</title><meta property='og:title' content='“We will rebuild”, confirms the&nbsp;mayor'><article><header><h1>“We will rebuild”, confirms the&nbsp;mayor<div></div></h1></header></article>";
    assert_eq!(
        parse(page, "en").title,
        "Railway bridge closed after storms"
    );
}
