use emalpha_newspaper::parse;
const OPEN:&str="<p>In the latest report on the news, shares fell to close at $304.41 on Friday, after an analyst report said the company cut its shipment plans.</p><p>The company reported a trading volume of 60.1 million on Friday, above the average for the past month.</p>";
const END:&str="<p>The analysts have been looking at the results of the company for the past few years and believe this is a significant shift in the way the business is run.</p>";
#[test]
fn marked_sibling_sections() {
    let page=format!("<article itemscope itemtype='http://schema.org/Article'><section class='chapter' itemprop='articleBody'>{OPEN}</section><a href='/news'>Read also: More stories from all over the world.</a><section class='chapter' itemprop='articleBody'>{}</section><section itemprop='articleBody' class='other'><p>A separate article about a company in a different part of the country.</p></section></article>", END.repeat(6));
    let t = parse(&page, "en").text;
    assert!(
        t.contains("60.1")
            && t.contains("analysts")
            && !t.contains("Read also")
            && !t.contains("separate article"),
        "{t}"
    );
}
#[test]
fn keep_public_prose_before_members_only_boundary() {
    let page=format!("<div id='cmsBody'><div class='inner'><div id='MembersOnlyCaution'>Members only</div>{OPEN}<div class='subscription'>{}</div></div></div>",END.repeat(6));
    let t = parse(&page, "en").text;
    assert!(t.contains("60.1") && !t.contains("analysts"), "{t}");
}
#[test]
fn multiple_subscription_classes() {
    let page=format!("<div id='cmsBody'><div class='inner'><div id='MembersOnlyCaution'>Members only</div>{OPEN}<div class='subscription active'>{}</div></div></div>",END.repeat(6));
    assert!(!parse(&page, "en").text.contains("analysts"));
}
#[test]
fn paid_section_is_not_part_of_public_opening() {
    let page=format!("<article itemscope itemtype='http://schema.org/Article'><section class='chapter' itemprop='articleBody'>{OPEN}</section><section data-access='paid' class='chapter' itemprop='articleBody'>{END}</section></article>");
    assert!(!parse(&page, "en").text.contains("analysts"));
}
#[test]
fn subscriber_notice_does_not_suppress_caller_retry() {
    let notice = "<div class='cons-pay-title'><var class='key-icon'></var>You've accessed an article available only to subscribers</div>";
    assert!(parse(notice, "en").text.is_empty());
    let body = parse(&format!("<article>{OPEN}{notice}</article>"), "en").text;
    assert!(body.contains("60.1") && !body.contains("subscribers"));
}
