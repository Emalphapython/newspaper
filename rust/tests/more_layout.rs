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
            parse(
                &page.replace("class='ad'", "class='ad' data-ad-slot='inline'"),
                "en"
            )
            .text,
            format!("{first}\n\n{last}"),
            "{wrapper}"
        );
        let visible = parse(&page, "en").text;
        assert!(visible.starts_with(first) && visible.ends_with(last));
        for variant in [page.replace(region, "other"), page.replace(last, "Short.")] {
            let text = parse(&variant, "en").text;
            if wrapper.contains("ads") {
                assert!(text.starts_with(first));
                assert_eq!(text, parse(&variant.replace(wrapper, "layout"), "en").text);
            } else {
                assert!(!text.contains(first));
            }
        }
        for excluded in [
            page.replace("<article>", "<article class='premium'>"),
            page.replace(wrapper, &format!("{wrapper} promo")),
        ] {
            assert!(!parse(&excluded, "en").text.contains(first), "{excluded}");
        }
    }
}
