use emalpha_newspaper::parse;

#[test]
fn title_separators_can_belong_to_a_heading_inside_a_navigation_control() {
    for (title, og, heading) in [
        (
            "Housing costs in York/Leeds",
            "Housing costs in York/Leeds",
            "Housing costs in York/Leeds",
        ),
        (
            "Video: New train service opens | Daily",
            "New train service opens",
            "New train service opens",
        ),
        (
            "Fuel prices - New discount approved - Transport - Daily",
            "New discount approved",
            "Fuel prices - New discount approved",
        ),
        (
            "Average spending in the region | 2025",
            "Average spending in the region | 2025  | Gazette",
            "Average spending in the region | 2025",
        ),
    ] {
        let page = format!("<title>{title}</title><meta property='og:title' content='{og}'><nav><h1>{heading}</h1><p>The local chamber is offering discounts on all tickets until the end of the week.</p></nav>");
        let a = parse(&page, "en");
        assert_eq!(a.title, heading);
        assert!(a.text.is_empty());
    }
}

#[test]
fn unrelated_controls_cannot_rename_an_article() {
    for nav in [
        "<nav><h1>Get our daily alerts</h1></nav>",
        "<nav><div hidden><h1>Join us for free</h1></div></nav>",
    ] {
        let page = format!("<title>City council approves funding | Daily</title><meta property='og:title' content='Join us for free'>{nav}");
        assert_eq!(parse(&page, "en").title, "City council approves funding");
    }
}

#[test]
fn truncated_title_yields_to_a_corroborated_full_heading() {
    let page = "<title>Οι τιμές αναμένεται να... | Ειδήσεις</title><meta property='og:title' content='Οι τιμές  αναμένεται να αυξηθούν'><h1>Οι τιμές αναμένεται να αυξηθούν</h1>";
    assert_eq!(parse(page, "el").title, "Οι τιμές αναμένεται να αυξηθούν");
}

#[test]
fn a_longer_brand_suffix_cannot_replace_a_chinese_heading() {
    let page = "<title>太阳能电池的价格有所下降_经济新闻与技术发展观察 Morning News</title><h1>太阳能电池的价格有所下降</h1>";
    assert_eq!(parse(page, "zh").title, "太阳能电池的价格有所下降");
}

#[test]
fn metadata_whitespace_does_not_replace_an_unrelated_document_title() {
    let page="<title>City council approves financing | Daily</title><meta property='og:title' content='New sports&nbsp;stadium opens'><h1>New sports stadium opens</h1>";
    assert_eq!(parse(page, "en").title, "City council approves financing");
}
