use emalpha_newspaper::parse;
const LEAD: &str = "Kim ngạch xuất khẩu toàn ngành 11 tháng đạt trên 44 tỷ USD";
const BODY:&str="<p>The officials said that the banks had been warned after the meeting in the capital.</p><p>The government will meet the banks again at the end of the year to discuss the changes.</p>";
#[test]
fn alternative_headline() {
    let h=format!("<meta name='description' content='{LEAD}'><div class='articleContent'><p itemprop='alternativeHeadline' class='postLead'>{LEAD}</p><div class='article-text'>{BODY}{BODY}{BODY}{BODY}</div></div>");
    check(&h, "postLead");
}
#[test]
fn heading_intro() {
    let h=format!("<meta property='og:description' content='{LEAD}'><div class='article'><div class='article__header'><h1>Bank inquiry results</h1><div class='article__sapo cms-desc'><p>{LEAD}</p></div></div><div><div><article><div class='article-body'>{BODY}{BODY}{BODY}{BODY}</div></article></div></div></div>");
    check(&h, "article__sapo cms-desc");
}
fn check(h: &str, class: &str) {
    let t = parse(h, "en").text;
    assert!(t.starts_with(LEAD) && t.contains("government"), "{t}");
    assert_eq!(t.matches(LEAD).count(), 1);
    assert!(!parse(
        &h.replace(
            &format!("class='{class}'"),
            &format!("hidden class='{class}'")
        ),
        "en"
    )
    .text
    .contains(LEAD));
}
