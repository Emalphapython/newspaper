use emalpha_newspaper::parse_with_url;

const URL: &str = "https://paper.example/rail";
const HEAD: &str = "Le conseil municipal approuve deux arrêts de train";
const DECK: &str = "Les deux arrêts de train permettront aux voyageurs de rejoindre le centre dès la semaine prochaine.";
const NOTICE: &str = "Please log in to continue reading this article on our website.";

fn page(streamed: bool) -> String {
    let meta = format!(
        r#"<title>{HEAD}</title><link rel="canonical" href="{URL}">
    <meta property="og:title" content="{HEAD}"><meta property="og:type" content="article">
    <meta property="og:url" content="{URL}"><meta property="og:description" content="{DECK}">"#
    );
    let part = if streamed {
        ""
    } else {
        r#","hasPart":{"@type":"WebPageElement","isAccessibleForFree":false,"cssSelector":".paywall"}"#
    };
    let article = format!(
        r#"<script type="application/ld+json">{{"@type":"NewsArticle","headline":"{HEAD}",
     "description":"{DECK}","mainEntityOfPage":{{"@id":"{URL}"}},"isAccessibleForFree":false{part}}}</script>"#
    );
    if streamed {
        format!(
            r#"{meta}<body><!--$?--><template id="B:1"></template><!--/$-->
    <div hidden id="S:1"><template id="P:2"></template></div>
    <div hidden id="S:2">{article}<template id="P:4"></template></div>
    <script>$RS("S:2","P:2")</script>
    <div hidden id="S:4"><hgroup><div><h1>{HEAD}</h1><h2>{DECK}</h2>
    <div>Article réservé aux abonnés</div></div></hgroup></div>
    <script>$RS("S:4","P:4")</script><script>$RC("B:1","S:1")</script>"#
        )
    } else {
        format!(
            r#"{meta}{article}<main><div class="article-header"><div>
    <div><style>h1{{color:black}}</style><h1>{HEAD}</h1></div><style>h2{{color:gray}}</style><h2>{DECK}</h2>
    </div></div><style>p{{margin:0}}</style><article><p>{NOTICE}</p>
    <div hidden class="paywall"><p>The minutes of the meeting were archived in the town hall.</p></div>
    </article></main>"#
        )
    }
}

#[test]
fn a_subscription_prompt_can_outscore_the_public_subheading() {
    let japanese =
        "工事が予定より早く終わったため、来月の二日には東側の二つの駅が利用できるようになる";
    let chinese = "新的公交线路将于明天上午六点开始运行，老人和学生可以免费搭乘，无需申请通行证。";
    let ja = page(false)
        .replace(HEAD, "開通日は来月の予定")
        .replace(DECK, japanese)
        .replacen(japanese, &format!("{japanese}。"), 1);
    let zh = page(false)
        .replace(HEAD, "河下村开通两条新公交线路")
        .replace(DECK, chinese)
        .replace("/rail", "/公交");
    assert_eq!(parse_with_url(&ja, URL, "ja").text, japanese);
    assert_eq!(
        parse_with_url(&zh, "https://paper.example/%E5%85%AC%E4%BA%A4", "zh").text,
        chinese
    );
}

#[test]
fn only_the_completed_stream_heading_can_supply_a_subtitle() {
    let html = page(true).replace("/rail", "/rail/");
    assert_eq!(parse_with_url(&html, URL, "fr").text, DECK);
    for broken in [
        html.replace("$RS", "$RX"),
        html.replace("$RC", "$RX"),
        html.replace("id=\"S:2\"", "id=\"S:2\" data-access='paid'"),
        html.replace("id=\"P:4\"", "id=\"P:4\" data-access='paid'"),
        html.replace("id=\"B:1\"", "id=\"B:1\" class='paywall'"),
        html.replace("<body>", "<body hidden>"),
        html.replace("<hgroup>", "<hgroup><h1>Another story</h1>"),
        html.replace("<hgroup>", "<section>")
            .replace("</hgroup>", "</section>"),
    ] {
        assert!(!parse_with_url(&broken, URL, "fr").text.contains(DECK));
    }
}

#[test]
fn hidden_conflicting_and_unpublished_decks_cannot_cancel_the_retry() {
    for html in [page(false), page(true)] {
        let html = html.replace(HEAD, "河下村开通两条新公交线路").replace(
            DECK,
            "新的公交线路将于明天上午六点开始运行，老人和学生可以免费搭乘，无需申请通行证。",
        );
        let expected =
            "新的公交线路将于明天上午六点开始运行，老人和学生可以免费搭乘，无需申请通行证。";
        for changed in [
            html.replace("<h2>", "<h2 hidden>"),
            html.replace("<h2>", "<h2 class='paywall'>"),
            html.replace("<h2>", "<h2 data-article-id='other'>"),
            html.replace("<h2>", "<h2 style='opacity:0'>"),
            html.replace("<h2>", "<style>h2{display:none}</style><h2>"),
            html.replace("<h2>", "<h2 role='button'>"),
            html.replace("<h2>", "<h2 aria-hidden='true'>"),
            html.replace("<h2>", "<h2 data-lock-content>"),
            html.replace("<h2>", "<h2 data-paid='true'>"),
            html.replace("<h2>", "<h2><span hidden>changed</span>"),
            html.replace("<h2>", "<h2>Another "),
            html.replace("<h1>", "<h1 hidden>"),
            html.replace("<h1>", "<h1>Other "),
            html.replace("og:description", "og:other"),
            html.replace("\"description\":\"", "\"description\":\"Other "),
            html.replace("\"headline\":", "\"isDraft\":true,\"headline\":"),
            html.replace(
                "rel=\"canonical\" href=\"",
                "rel=\"canonical\" href=\"https://other.example/",
            ),
            html.replace("\"@id\":\"", "\"@id\":\"https://other.example/"),
        ] {
            assert!(
                !parse_with_url(&changed, URL, "zh").text.contains(expected),
                "{changed}"
            );
        }
        assert!(!parse_with_url(&html, "https://paper.example/other", "zh")
            .text
            .contains(expected));
    }
}

#[test]
fn require_a_fact_beyond_the_headline_and_a_displayed_current_heading() {
    let stream = page(true);
    for pitch in [
        "Le conseil municipal approuve deux arrêts de train !",
        "Le conseil municipal approuve deux arrêts de train — en direct",
        "Deux arrêts de train approuvés. Abonnez-vous pour lire le vote du conseil municipal.",
        "Get exclusive access to our report on the conseil municipal and the two arrêts de train.",
        "The city is offering a discount to new readers of the newspaper.",
        NOTICE,
    ] {
        assert!(
            parse_with_url(&stream.replace(DECK, pitch), URL, "fr")
                .text
                .is_empty(),
            "{pitch}"
        );
    }
    for flag in [
        "class='old-edition' data-version='old'",
        "class='marketing' data-sponsored='true'",
        "class='desktop-only' aria-hidden='true'",
        "data-version='stale'",
        "data-edition='other'",
        "data-device='mobile' style='display:none'",
    ] {
        let page = stream.replace("<hgroup>", &format!("<hgroup {flag}>"));
        assert!(parse_with_url(&page, URL, "fr").text.is_empty(), "{flag}");
    }
    let detached = stream.replace(&format!("<h2>{DECK}</h2>"), "");
    assert!(parse_with_url(&detached, URL, "fr").text.is_empty());
}

#[test]
fn the_restricted_selector_can_have_any_name_and_cannot_include_the_subtitle() {
    let deck = "新的公交线路将于明天上午六点开始运行，老人和学生可以免费搭乘，无需申请通行证。";
    let html = page(false)
        .replace("paywall", "edition")
        .replace("article-header", "masthead")
        .replace(HEAD, "河下村开通两条新公交线路")
        .replace(DECK, deck);
    let long_list = ".page [data-widget='extra'], ".repeat(19);
    let sheet = format!("<style>{long_list} .layout-wrapper {{display:none}}</style>");
    let public = format!("{sheet}{html}");
    assert_eq!(parse_with_url(&public, URL, "zh").text, deck);
    for changed in [
        public.replace(".layout-wrapper", "h2"),
        public.replace(".edition", ".masthead"),
        public.replace(".edition", ".edition, .masthead"),
        public.replace(".edition", "[data-private]"),
        public.replace("<h2>", "<h2 class='edition'>"),
        public.replace(".edition", ".edition, .edition"),
        public.replace("h2{color:gray}", "h2{opacity:0}"),
        public.replace("h2{color:gray}", "h2{content-visibility:hidden}"),
    ] {
        assert!(
            !parse_with_url(&changed, URL, "zh").text.contains(deck),
            "{changed}"
        );
    }
}

#[test]
fn distinguish_reporting_about_subscriptions_from_offers() {
    let head = "Rivermark Group reports subscriber losses";
    let article = page(true).replace(HEAD, head);
    for line in [
        "Rivermark Group lost 70,000 subscribers in December after its price increase.",
        "Rivermark Group said subscription revenues fell by 11 percent from September.",
    ] {
        assert_eq!(
            parse_with_url(&article.replace(DECK, line), URL, "en").text,
            line
        );
    }
    for pitch in [
        "Subscribe to Rivermark Group for our latest reports and unlimited online access.",
        "Get exclusive access to Rivermark Group reports with a free trial today.",
    ] {
        assert!(parse_with_url(&article.replace(DECK, pitch), URL, "en")
            .text
            .is_empty());
    }
    let chinese = page(true).replace(HEAD, "河下村开通两条新公交线路");
    for pitch in [
        "欢迎订阅我们的公交线路新闻服务，每天免费获取最新线路，享受七天免费试用。",
        "公共交通服务中心、两条公交线路全新推出，请扫码下载我们的软件，优惠限时发放。",
    ] {
        assert!(parse_with_url(&chinese.replace(DECK, pitch), URL, "zh")
            .text
            .is_empty());
    }
}

#[test]
fn page_metadata_cannot_make_another_owners_content_public() {
    let deck = "新的公交线路将于明天上午六点开始运行，老人和学生可以免费搭乘，无需申请通行证。";
    let page = page(false)
        .replace(HEAD, "河下村开通两条新公交线路")
        .replace(DECK, deck);
    let html = format!("<html lang='zh' data-theme='light'>{page}</html>");
    let declared = html.replace("paywall", "subscriber-region");
    let absent = declared.replace("class=\"subscriber-region\"", "class=\"other\"");
    let paid = format!("<meta name='article.access' content='paid'>{absent}");
    assert_eq!(parse_with_url(&paid, URL, "zh").text, deck);
    for bad in [
        absent,
        html.replace("class=\"article-header\"", "class=\"article-header\" data-post-url='/other'"),
        html.replace("<h2>","<h2 itemid='/other'>"),
        html.replace("<article>", "<article data-article-url='/other'>"),
        html.replace("<div hidden", "<div itemid='/other' hidden"),
        html.replace("\"headline\":", "\"@id\":\"https://paper.example/other#article\",\"headline\":"),
        html.replace("\"headline\":", "\"mainEntity\":{\"@id\":\"https://paper.example/other\"},\"headline\":"),
        format!("{html}<script type='application/ld+json'>{{\"@type\":\"NewsArticle\",\"isDraft\":true}}</script>"),
        format!("{paid}<footer class='subscriber-region'></footer>"),
        paid.replace("class=\"article-header\"", "class=\"subscriber-region\""),
    ] {
        assert!(!parse_with_url(&bad, URL, "zh").text.contains(deck),"{bad}");
    }
}

#[test]
fn display_labels_and_benign_attributes_do_not_cancel_a_corroborated_heading() {
    for html in [page(true), page(false)] {
        let line = "新的公交线路将于明天上午六点开始运行，老人和学生可以免费搭乘，无需申请通行证。";
        let html = html
            .replace(HEAD, "河下村开通两条新公交线路")
            .replace(DECK, line);
        for attr in [
            "role='heading' lang='zh-Hans' aria-level='2' dir='ltr' data-device='mobile'",
            "class='mobile marketing ad-copy desktop-only printOnly'",
            "style='color:gray;opacity:1;content-visibility:visible'",
            "data-lock-content='false'",
            "data-track-id='section-5' data-image-url='/img' itemprop='description'",
        ] {
            let doc = html.replace("<h2>", &format!("<h2 {attr}>"));
            assert_eq!(parse_with_url(&doc, URL, "zh").text, line, "{attr}");
        }
    }
}

#[test]
fn visibility_follows_the_completed_destination() {
    let stream = page(true);
    let ordinary =
        format!("<style>hgroup {{color:navy}} [hidden] {{display:none}}</style>{stream}");
    let section = stream
        .replace("<hgroup>", "<section role='region'><hgroup>")
        .replace("</hgroup>", "</hgroup></section>");
    assert_eq!(parse_with_url(&ordinary, URL, "fr").text, DECK);
    assert_eq!(parse_with_url(&section, URL, "fr").text, DECK);
    for rule in ["body > hgroup h2{display:none}", "body h2{opacity:0}"] {
        let hidden = format!("<style>{rule}</style>{stream}");
        assert!(parse_with_url(&hidden, URL, "fr").text.is_empty());
    }
}

#[test]
fn an_inactive_heading_is_not_a_public_summary() {
    // A CJK deck is recovered only by the new public heading path.
    let deck = "新的公交线路将于明天上午六点开始运行，老人和学生可以免费搭乘，无需申请通行证。";
    let html = page(false)
        .replace(HEAD, "河下村开通两条新公交线路")
        .replace(DECK, deck);
    for css in [
        "h2{opacity:0%}",
        "main{content-visibility:hidden}",
        "h2{visibility:collapse}",
        "h2{font-size:0}",
        "h2{color:transparent}",
        "@media screen { h2 { display:none }}",
        "@layer local; h2{display:none}",
        "a:hover, h2{display:none}",
        "p::before,h2 {display:none}",
        "body{& h2 {visibility:hidden}}",
        "main{filter:opacity(0)}",
        "h2{clip-path:inset(100%)}",
        "h2 { display:var(--hidden) }",
    ] {
        let input = format!("{}<style>{css}</style>", html);
        assert_eq!(parse_with_url(&input, URL, "zh").text, "", "{css}");
    }
    let styles = (0..70)
        .map(|i| format!(".footer-{i}"))
        .collect::<Vec<_>>()
        .join(", ");
    let subject = format!("{}<style>{styles}{{display:none}}</style>", html);
    assert_eq!(parse_with_url(&subject, URL, "zh").text, deck);
    let end = subject.replace("{display:none}", ", h2 {display:none}");
    assert_eq!(parse_with_url(&end, URL, "zh").text, "");
}

#[test]
fn split_declarations_cannot_make_an_unavailable_summary_public() {
    for stream in [true, false] {
        let deck = "新的公交线路将于明天上午六点开始运行，老人和学生可以免费搭乘，无需申请通行证。";
        let html = page(stream)
            .replace(HEAD, "河下村开通两条新公交线路")
            .replace(DECK, deck)
            .replace("<h2>", "<h2 class='summary'>");
        let open = r#"<script type="application/ld+json">"#;
        let (_, rest) = html.split_once(open).unwrap();
        let (raw, _) = rest.split_once("</script>").unwrap();
        let mut item: serde_json::Value = serde_json::from_str(raw).unwrap();
        item["@id"] = serde_json::json!(format!("{URL}#story"));
        let part = serde_json::json!({"@type":"NewsArticle","@id":item["@id"],
            "hasPart":{"@type":"WebPageElement","cssSelector":".summary","isAccessibleForFree":false}});
        let graph = serde_json::json!({"@graph":[item,part]});
        let competing = html.replace(raw, &graph.to_string());
        assert_eq!(parse_with_url(&competing, URL, "zh").text, "");
        let nested = format!("{html}<style>h2 {{ display:none; & span {{ color:red }} }}</style>");
        assert_eq!(parse_with_url(&nested, URL, "zh").text, "");
        assert_eq!(parse_with_url(&html, URL, "zh").text, deck);
    }
}

#[test]
fn a_completed_boundary_can_remove_its_fallback_copy() {
    let deck = "新的公交线路将于明天上午六点开始运行，老人和学生可以免费搭乘，无需申请通行证。";
    for stream in [false, true] {
        let html = page(stream)
            .replace(HEAD, "河下村开通两条新公交线路")
            .replace(DECK, deck);
        let script = r#"<script type="application/ld+json">"#;
        let foreign = html.replace(
            script,
            r#"<script data-url="/other" type="application/ld+json">"#,
        );
        assert_eq!(parse_with_url(&foreign, URL, "zh").text, "");
        let late = format!("{html}<style>h2 {{ & span {{ color:red }} display:none; }}</style>");
        assert_eq!(parse_with_url(&late, URL, "zh").text, "");
        let expired = if stream {
            let stale = html.replace("<!--/$-->", "<hgroup>Loading</hgroup><!--/$-->");
            format!("{stale}<style>hgroup:only-of-type h2{{display:none}}</style>")
        } else {
            let stale = html
                .replace("<main>", r#"<main><!--$?--><template id="B:1"></template>"#)
                .replace("<article>", "<!--/$--><article>");
            format!(
                r#"{stale}<div hidden id="S:1"><h2>Replacement heading</h2></div><script>$RC("B:1","S:1")</script>"#
            )
        };
        assert!(parse_with_url(&expired, URL, "zh").text.is_empty());
        let raw = html
            .split_once(script)
            .unwrap()
            .1
            .split_once("</script>")
            .unwrap()
            .0;
        let array = html.replace(
            raw,
            &format!(r#"[{{"@type":"WebPage"}},{raw},{{"@type":"ImageObject"}}]"#),
        );
        assert_eq!(parse_with_url(&array, URL, "zh").text, deck);
    }
}
