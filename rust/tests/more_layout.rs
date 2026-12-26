use emalpha_newspaper::parse;

#[test]
fn story_columns_with_share_or_ad_placement_keep_prose_only() {
    let first = "The city council has agreed to open the new park to the public this summer after a long debate.";
    let last = "The park will have a new playground and a footpath to the town centre when it opens in July.";
    for (wrapper, region) in [
        ("has-fixed-share", "asset-content"),
        ("sticky-ads-inbody", "content-body"),
        ("disable-auto-google-ads", "wysiwyg-content"),
        ("thb-post-share-container", "entry-content"),
        ("@article:min-h-share-rail", "article-flow"),
        ("social-embeds-responsive", "post__content"),
    ] {
        let page = format!("<p>Updated today.</p><article><div class='{wrapper}'><div class='{region}'><p>{first}</p><div class='ad'><p>Sponsored</p></div><p>{last}</p></div></div></article>");
        assert_eq!(
            parse(&page, "en").text,
            format!("{first}\n\n{last}"),
            "{wrapper}"
        );
        for excluded in [
            page.replace(region, "other"),
            page.replace("<article>", "<article class='premium'>"),
            page.replace(wrapper, &format!("{wrapper} promo")),
            page.replace(last, "Short."),
        ] {
            assert!(!parse(&excluded, "en").text.contains(first), "{excluded}");
        }
    }
}
