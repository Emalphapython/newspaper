use emalpha_newspaper::parse;

const LEAD: &str =
    "県内の小学校では新学期の開始に向けて準備が進み、教育委員会は新しい通学路を発表しました。";
const DETAIL: &str =
    "通学路には安全対策として横断歩道が設置され、新学期から警備員が配置される予定です。";
const AD: &str = "この商品の購入者には特別な割引があります。今すぐお申し込みください。";

fn page(class: &str, summary: &str) -> String {
    format!("<meta property='og:description' content='{summary}'><main><article><h1>新しい通学路</h1><section class='{class}'><div><p><span>{LEAD}</span></p></div><div class='ad'><p>{AD}</p></div><h2>安全対策</h2><p>{DETAIL}</p></section></article></main>")
}

#[test]
fn placement_scope_keeps_the_story_but_not_nested_ads() {
    for class in ["article_inline_ad_target", "story-inline-ad-target"] {
        let text = parse(&page(class, LEAD), "ja").text;
        assert!(text.contains(LEAD) && text.contains(DETAIL), "{text}");
        assert!(!text.contains(AD));
    }
}

#[test]
fn unrelated_or_separately_flagged_placement_stays_excluded() {
    for (class, summary) in [
        ("article_inline_ad_target", AD),
        ("article_inline_ad_target promo", LEAD),
        ("inline_ad_placement", LEAD),
        ("article_inline_ad_target ad", LEAD),
    ] {
        assert!(!parse(&page(class, summary), "ja").text.contains(DETAIL));
    }
}

#[test]
fn a_center_column_between_ad_slots_keeps_its_reporting() {
    let page = format!(
        "<article><div class='press-pre-ad-layout press-post-article-grid'>
        <aside class='press-after-ad-left'><p>{AD}</p></aside>
        <div class='press-pre-ad-center'><div class='press-article-inner'>
          <div class='press-article-body'><p>{LEAD}</p>
          <div class='ad'><p>{AD}</p></div><p>{DETAIL}</p></div>
        </div></div>
        <div class='press-side-ad'><p>{AD}</p></div>
        </div></article>"
    );
    let text = parse(&page, "ja").text;
    assert!(text.contains(LEAD) && text.contains(DETAIL), "{text}");
    assert!(!text.contains(AD));
    for bad in [
        page.replace("press-pre-ad-center", "press-pre-ad-center promo"),
        page.replace("press-pre-ad-layout", "press-pre-ad-layout ad"),
        page.replace("press-article-body", "press-ad-body"),
        page.replace("press-post-article-grid", "press-banner-grid"),
        page.replace("press-article-inner", "other-article-inner"),
        page.replace("<article>", "<main>")
            .replace("</article>", "</main>"),
    ] {
        assert!(!parse(&bad, "ja").text.contains(DETAIL));
    }
}
