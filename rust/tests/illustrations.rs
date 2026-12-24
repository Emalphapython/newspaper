use emalpha_newspaper::parse;
const P:&str="<p>The city council agreed to build more homes for the families in the region this year.</p><p>The people of the town can apply for one of the new homes from the start of next week.</p>";
#[test]
fn bar_labels() {
    let title = "The number of houses completed in the region over the last two years";
    let html=format!("<article>{P}<figure><div>{title}</div><div><svg role='img' aria-label='{title}'><rect><title>May 2025: 94</title></rect><rect><title>May 2026: 98</title></rect><rect hidden><title>June: 777</title></rect></svg></div></figure><p>The mayor expects that the work will be complete by the end of this year.</p></article>");
    let text = parse(&html, "en").text;
    assert!(
        text.contains("May 2025: 94\n\nMay 2026: 98") && !text.contains("777"),
        "{text}"
    );
    assert!(
        !parse(&html.replace("<svg", "<svg aria-hidden='true'"), "en")
            .text
            .contains("94")
    );
}
#[test]
fn caption_and_post() {
    let cap = "The town on the banks of the river has become a popular place to live.";
    let post = "We are delighted to see the new homes available for the people of our town.";
    let html=format!("<article><header><div><figure><img alt='{cap}'><figcaption><span>{cap}</span><cite>Wire</cite></figcaption></figure></div></header><div>{P}<div><div><div><blockquote class='twitter-tweet'><p>{post} <a href='x'>photo</a></p>— Mayor <a href='https://x.com/m/status/4'>May 2026</a></blockquote></div></div></div><p>The mayor expects that the work will be complete by the end of this year.</p></div></article>");
    let text = parse(&html, "en").text;
    assert!(
        text.starts_with(cap) && text.contains(post) && text.contains("— Mayor"),
        "{text}"
    );
}
