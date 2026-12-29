use emalpha_newspaper::parse;

const LEAD: &str =
    "政府は来年度の予算案に地域の学校を支援する新たな仕組みを導入する方針を発表しました。";
fn page(header: &str, attrs: &str) -> String {
    format!("{header}<div {attrs}><p>{LEAD}</p><div class='ad'><p>この広告をご覧になった方には特別な割引があります。</p></div></div>")
}

#[test]
fn article_header_and_body_confirm_placement_hook() {
    for class in [
        "ad_sp_article_body_tcd",
        "ad_mobile_article_body",
        "ad_pc_article_body",
    ] {
        let attrs = format!("class='article-body {class}'");
        for header in [
            "<div class='article-header'><h1>新年度予算</h1></div>",
            "<header><h1>新年度予算</h1></header>",
        ] {
            let html = page(header, &attrs);
            let text = parse(&html, "ja").text;
            assert!(text.starts_with(LEAD));
            assert_eq!(
                text,
                parse(&html.replace("class='ad'", "class='box'"), "ja").text
            );
            let slot = html.replace("class='ad'", "class='ad' data-ad-slot='inline'");
            assert_eq!(parse(&slot, "ja").text, LEAD);
        }
    }
}

#[test]
fn placement_hook_is_not_an_override_for_advertising() {
    let header = "<div class='article-header'><h1>新年度予算</h1></div>";
    for attrs in [
        "class='ad_sp_article_body_tcd'",
        "class='article-body ad_mobile_article_body_banner'",
    ] {
        let html = page(header, attrs);
        assert!(parse(&html, "ja").text.starts_with(LEAD));
        assert!(
            parse(&page(header, &format!("{attrs} data-ad-slot='top'")), "ja")
                .text
                .is_empty()
        );
    }
    for attrs in [
        "class='article-body ad_sp_article_body_tcd promo'",
        "class='article-body ad_sp_article_body_tcd' hidden",
    ] {
        assert!(parse(&page(header, attrs), "ja").text.is_empty(), "{attrs}");
    }
    let hook = page("", "class='article-body ad_sp_article_body_tcd'");
    assert!(parse(&hook, "ja").text.starts_with(LEAD));
}
