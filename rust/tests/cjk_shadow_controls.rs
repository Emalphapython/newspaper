use emalpha_newspaper::inspect;

const BUDGET: &str = "政府は来年度から地方自治体の予算を増額し、通学支援に利用することを明らかにした。新しい制度の詳細は次回の会議で公表される予定だ。";
const PRICES: &str = "국내 생산자물가는 지난달 가공식품 가격이 오르면서 소폭 상승했다. 식료품 가격은 지난해 같은 달보다 높은 수준으로 집계됐다.";

fn body(html: &str, lang: &str) -> String {
    inspect(html, "https://news.example/report", lang)
        .article
        .text
}

#[test]
fn editorial_layout_does_not_override_restricted_or_unrelated_ancestors() {
    for (lang, title, container, prose) in [
        ("ja", "来年度の予算案", "<div class='article-body ad_sp_article_body_tcd'><p>CONTENT</p></div>", BUDGET),
        ("ja", "来年度の予算案", "<section class='article_inline_ad_target'><p>CONTENT</p></section>", BUDGET),
        ("ko", "생산자물가 상승", "<div class='aside-left'><div class='article'><div id='articleContents'><p>CONTENT</p></div></div></div>", PRICES),
    ] {
        let heading = format!("<h1>{title}</h1>");
        let visible = body(&format!("<main>{heading}<p>{prose}</p></main>"), lang);
        assert!(visible.contains(prose), "{visible}");
        let story = container.replace("CONTENT", prose);
        let label=format!("<main>{heading}<div class='ad'>{story}</div></main>");
        assert_eq!(body(&label,lang),prose);
        for ancestor in ["div hidden", "div data-access='paid'", "div class='ad' data-ad-slot='rail'", "div class='related'", "nav"] {
            let tag = ancestor.split_whitespace().next().unwrap();
            let html = format!("<main>{heading}<{ancestor}>{story}</{tag}></main>");
            assert!(!body(&html, lang).contains(prose), "{ancestor} {container}");
        }
    }
}

#[test]
fn a_linked_ranking_is_not_a_missing_article() {
    let page = format!(
        "<main><article><h1>今年度の経済見通し</h1></article></main>
        <aside><div class='ranking'><article><a href='/school'>{BUDGET}</a></article>
        <article><a href='/prices'>{PRICES}</a></article></div></aside>"
    );
    for lang in ["ja", "ko"] {
        let output = body(&page, lang);
        assert!(output.is_empty(), "{output}");
    }
}

#[test]
fn ad_target_layout_never_promotes_inline_ads_or_other_stories() {
    let end = "自治体では新年度の開始に合わせて学校までの交通費の補助を申請できるようにする。支給額の上限は年間三万円になる。";
    let unrelated = "東京市場で大手自動車メーカーの株価が上昇した。投資家は海外販売台数が大幅に増加すると予測している。";
    for layout in [
        "article-body",
        "article-body ad_sp_article_body_tcd",
        "article_inline_ad_target",
    ] {
        for attr in [
            "class='ad' data-ad-slot='inline'",
            "class='related'",
            "hidden",
            "data-access='paid'",
        ] {
            let html = format!(
                "<meta property='og:description' content='{BUDGET}'><main><article><h1>来年度の予算案</h1><section class='{layout}'>
                <p>{BUDGET}</p><div {attr}><p>{unrelated}</p></div><p>{end}</p>
                </section></article></main>"
            );
            let text = body(&html, "ja");
            assert!(!text.contains(unrelated), "{layout} {attr}: {text}");
            assert_eq!(text, format!("{BUDGET}\n\n{end}"), "{layout} {attr}");
            if attr.contains("data-ad-slot") {
                // Without an explicit placement this is indistinguishable from
                // another visible paragraph. Keep both facts in order.
                let label = body(&html.replace(attr, "class='ad'"), "ja");
                assert_eq!(label, body(&html.replace(attr, "class='box'"), "ja"));
                assert!(label.starts_with(BUDGET) && label.ends_with(end));
            }
        }
    }
}
