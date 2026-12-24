use emalpha_newspaper::parse;

#[test]
fn story_continues_after_button() {
    let a = "The city has opened a new library after years of planning and construction.";
    let b = "The new building has room for thousands of books and a large meeting hall.";
    let c = "The mayor said the library would open on Monday morning for the first time.";
    let html = format!(
        r#"<article><div data-testid="article-body"><div><p>{a}</p></div>
        <div><button aria-label="Story Continues">Story Continues</button></div>
        <div class="read-more-wrapper" style="display:none"><p>{b}</p><p>{c}</p></div>
        </div></article>"#
    );
    assert_eq!(parse(&html, "en").text, format!("{a}\n\n{b}\n\n{c}"));
    assert_eq!(
        parse(&html.replace("Story Continues", "Related Stories"), "en").text,
        a
    );
}

#[test]
fn span_with_breaks_beats_reporter_profile() {
    let a = "소상공인시장진흥공단이 지역별 소비 흐름과 온누리상품권 이용 데이터를 활용해 지방정부의 지역경제 활성화 정책 수립을 지원한다.";
    let b = "소진공은 지난 4일 경북 경주시 황리단길에서 데이터 기반 지역 활성화 정책 협력 간담회를 개최했다고 7일 밝혔다.";
    let html = format!(
        r#"<main><section><div><div id="newsView" class="edit-txt"><span>{a}<br><br>{b}<br><br></span></div>
        <div class="reporter_wrap"><div><p>정준엽 기자</p><p>reporter@example.com 02) 3153-2610</p><p>이 기자의 기사를 구독하시려면 구독 신청 버튼을 눌러주세요.</p></div></div></div></section></main>"#
    );
    assert_eq!(parse(&html, "ko").text, format!("{a}\n\n{b}"));
}

#[test]
fn subtitle_before_span_body_is_preserved() {
    let subtitle = "유치전략·대외협력·시민참여 3개 분과 가동";
    let a = "부산시가 2028년 주요 20개국(G20) 정상회의 유치를 위한 범시민 협력체계를 공식 출범시키고 본격적인 유치 활동에 나섰다.";
    let b = "부산시는 18일 오후 3시 벡스코 컨벤션홀에서 ‘2028 G20 정상회의 부산 범시민추진위원회’ 출범식을 열었다.";
    let html = format!(
        r#"<main><section><div><p class="s-tit">{subtitle}</p>
        <div id="newsView" class="edit-txt"><span>{a}<br><br>{b}<br><br></span></div>
        </div></section></main>"#
    );
    assert_eq!(parse(&html, "ko").text, format!("{subtitle}\n\n{a}\n\n{b}"));
    let split = html.replacen("<br><br>", "<br><br></span><span>", 1);
    assert_eq!(
        parse(&split, "ko").text,
        format!("{subtitle}\n\n{a}\n\n{b}")
    );
}

#[test]
fn localized_expand_control_belongs_to_the_article() {
    let lead = "The city has opened a new library after years of planning and construction.";
    let more = "The mayor announced that a further building will open in October.";
    let end = "Each school in the district will receive funding to buy new books.";
    let html = format!(
        r#"<article><div data-testid="article-body"><p>{lead}</p>
        <div class="readmore"><button aria-label="Weiterlesen" class="readmore-button">Weiterlesen</button></div>
        <div class="read-more-wrapper" data-testid="read-more" style="display:none"><p>{more}</p><p>{end}</p></div>
        </div></article>"#
    );
    assert_eq!(
        parse(&html, "en").text,
        format!("{lead}\n\n{more}\n\n{end}")
    );
    for other in [
        html.replace("article-body", "related"),
        html.replace("readmore-button", "login"),
        html.replace("<button ", "<button hidden "),
        html.replace("<button ", "<button style='display:none' "),
        html.replace(
            "class=\"readmore\"",
            "class=\"readmore\" aria-hidden='true'",
        ),
        html.replace("style=", "data-access='paid' style="),
        html.replace("style=", "hidden style="),
    ] {
        assert_eq!(parse(&other, "en").text, lead);
    }
}

#[test]
fn a_second_column_of_prices_is_not_a_locked_story() {
    let html = r#"<title>City wins the championship</title>
    <div class="row"><div class="col-lg-8"><h1>City wins the championship</h1>
    <div class="paywall" data-access="paid"></div></div>
    <div class="col-lg-4"><div><table><tr><th>Index</th><th>Value</th><th>Change</th></tr>
    <tr><td>Consumer inflation (October)</td><td>3.21%</td><td>-0.22</td></tr>
    <tr><td>Industrial production (October)</td><td>4.23%</td><td>0.82</td></tr>
    </table></div></div></div>"#;
    assert!(parse(html, "en").text.is_empty());
    let panel = html.replace("<h1>", "<div><h1>").replace(
        "</div></div>\n    <div class=\"col-lg-4\">",
        "</div></div><div><p>Our latest updates cover rainfall, travel delays and events across the region.</p><p>Industrial output reached a record high in December according to the latest survey.</p></div></div>\n    <div class=\"col-lg-4\">");
    assert!(parse(&panel, "en").text.is_empty());
    let declared = format!(
        r#"<script type="application/ld+json">{{"@type":"NewsArticle","isAccessibleForFree":false,"hasPart":{{"@type":"WebPageElement","isAccessibleForFree":false,"cssSelector":".paywall"}}}}</script>{}"#,
        panel.replace(
            r#"<div class="paywall" data-access="paid"></div>"#,
            r#"<div hidden><div class="paywall"></div></div>"#
        )
    );
    assert!(parse(&declared, "en").text.is_empty());
    let preview =
        "The home team won its first championship in twenty years after a dramatic final.";
    let public = panel.replace("</h1>", &format!("</h1><p>{preview}</p>"));
    assert_eq!(parse(&public, "en").text, preview);
    assert!(parse(
        &html.replace("paywall", "results").replace("paid", "free"),
        "en"
    )
    .text
    .contains("inflation"));
}

#[test]
fn public_subtitle_precedes_an_explicitly_paid_region() {
    let sub = "The city council expects the work to start in March after local elections.";
    let html = format!(
        r#"<meta property="og:description" content="{sub}"><main>
        <section><h1>Railway work to begin</h1><h2 class="content-head__subtitle">{sub}</h2></section>
        <article><span hidden itemprop="hasPart" itemscope itemtype="https://schema.org/WebPageElement">
        <meta itemprop="isAccessibleForFree" content="false"><meta itemprop="cssSelector" content=".paywalled-content"></span>
        <div class="paywalled-content"><p>Confidential. Detailed financial statements and construction plans will be issued later this week.</p></div></article></main>"#
    );
    assert_eq!(parse(&html, "en").text, sub);
    assert!(parse(&html.replace("<h2 ", "<h2 hidden "), "en")
        .text
        .is_empty());
    assert!(parse(&html.replace("<section>", "<section hidden>"), "en")
        .text
        .is_empty());
}
