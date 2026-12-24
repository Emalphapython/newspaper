use emalpha_newspaper::parse;

const STORY: &str =
    "市内を流れる川に新しい橋が完成し、明日の朝から歩行者も渡れるようになりました。";

#[test]
fn gate_layout_encloses_the_primary_story() {
    for (layout, region) in [
        ("gate-ad", "main"),
        ("--ad-gate", "article"),
        ("wrapper--with-breadcrumb", "main"),
        ("video-detail-breadcrumb", "main"),
    ] {
        let page = format!("<div class='{layout}'><{region}><h1>橋の完成</h1><p>{STORY}</p><div class='ad'><p>広告が表示されています。</p></div></{region}></div>");
        assert_eq!(parse(&page, "ja").text, STORY, "{layout}");
    }
}

#[test]
fn ad_position_class_can_coexist_with_an_article_body() {
    for token in ["ad_pc_article_body", "--ad-article"] {
        let page = format!("<article><div class='article-body {token}'><p>{STORY}</p><div class='m-ad-box'><p>これは広告です。</p></div></div></article>");
        assert_eq!(parse(&page, "ja").text, STORY);
    }
}

#[test]
fn layout_markers_alone_do_not_admit_ads_or_hidden_content() {
    for layout in [
        "gate-ad",
        "--ad-gate",
        "wrapper--with-breadcrumb",
        "video-detail-breadcrumb",
        "ad_pc_article_body",
        "--ad-article",
    ] {
        for page in [
            format!("<div class='{layout}'><p>{STORY}</p></div>"),
            format!(
                "<div class='{layout} promo'><main><h1>橋の完成</h1><p>{STORY}</p></main></div>"
            ),
            format!(
                "<div class='{layout}'><main hidden><h1>橋の完成</h1><p>{STORY}</p></main></div>"
            ),
        ] {
            assert_eq!(parse(&page, "ja").text, "");
        }
    }
}

#[test]
fn non_printing_link_lists_do_not_outscore_the_story() {
    let card =
        "<li><div><a href='/'>新しい橋</a><p>関連ニュースをこちらから読めます。</p></div></li>";
    let page=format!("<div class='gate-ad'><main><h1>橋の完成</h1><div><p>{STORY}</p></div><div class='notPrint'><ul>{}</ul></div></main></div>",card.repeat(12));
    assert_eq!(parse(&page, "ja").text, STORY);
}
