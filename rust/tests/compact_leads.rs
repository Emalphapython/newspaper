use emalpha_newspaper::parse;

#[test]
fn unspaced_lead_is_kept_once_between_corresponding_headline_and_body() {
    for (lang, title, lead, first, end, tag, other) in [
        (
            "ja",
            "市が通学定期券の助成を決定",
            "市は通学定期券の助成額を来月から一人あたり月額2,800円に引き上げる方針を決めた。",
            "申請書は各校の事務室で配布され、保護者が新年度の開始前に提出する。",
            "対象は市内に住む中学生で、隣の町から通う生徒は含まれない。",
            "section",
            "気象台は山間部で今夜から大雪の見込みと発表し、車での外出を控えるよう呼びかけた。",
        ),
        (
            "zh",
            "港务局下调春季仓储费",
            "港务局今天宣布，春季仓储费将下调至货物总价的1.8%，新方案已在昨天的会议上通过。",
            "各码头将在服务大厅公布具体办理流程，并由工作人员向货主解释费用变化。",
            "新政策仅适用于提前七天登记的货主，临时登记仍按原标准缴费。",
            "div",
            "气象台今天发布大风预警，山区部分道路将临时关闭，游客应提前修改旅行计划。",
        ),
    ] {
        let html = format!(
            "<title>{title}</title><main><header><h1>{title}</h1></header>\
             <div class='lead'><p>{lead}</p></div><{tag}><p>{first}</p><p>{end}</p></{tag}></main>"
        );
        let body = format!("{first}\n\n{end}");
        let full = format!("{lead}\n\n{body}");
        assert_eq!(parse(&html, lang).text, full, "{lang}");
        let repeated = html.replace(&format!("<{tag}>"), &format!("<{tag}><p>{lead}</p>"));
        assert_eq!(parse(&repeated, lang).text, full, "{lang}");
        for changed in [
            html.replace("<title>", r#"<script type='application/ld+json'>{"@type":"NewsArticle","isPublished":false,"isDraft":true}</script><title>"#),
            html.replace("<title>", r#"<script type='application/ld+json'>{"@type":"NewsArticle","isMembersOnly":true}</script><title>"#),
            html.replace("class='lead'", "class='lead' hidden"),
            html.replace("class='lead'", "class='lead' data-access='paid'"),
            html.replace("class='lead'", "class='lead' data-story-id='7'"),
            html.replace("class='lead'", "class='lead promo'"),
            html.replace("class='lead'", "class='lead' data-url='/other'"),
            html.replace("class='lead'", "class='lead' data-comment-id='5'"),
            html.replace("class='lead'", "class='box'"),
            html.replace("<h1>", "<h1 hidden>"),
            html.replace("<title>", "<title>別件"),
            html.replace(lead, other),
            html.replace(lead, &format!("<a href='/other'>{lead}</a>")),
            html.replace(&format!("<{tag}>"), &format!("<article><{tag}>"))
                .replace("</main>", "</article></main>"),
        ] {
            assert_eq!(parse(&changed, lang).text, body, "{lang} {changed}");
        }
    }
}
