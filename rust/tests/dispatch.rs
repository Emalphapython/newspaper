use emalpha_newspaper::inspect;

const PAGE: &str = "https://news.example/markets/123";
const NEWS: &str = "交易所公布本周钴库存减少900吨，降至29500吨。";
const OTHER: &str = "市场研究公司宣布新的网络搜索服务将于今晚在全国上线。";
const TIME: &str = "<div><time>2026-11-03 14:34:52</time></div>";

fn page(body: &str) -> String {
    format!(
        "<title>交易所公布本周钴库存......_市场动态</title>
        <meta name='description' content='{NEWS}'>
        <div>打开客户端</div>
        <main>{body}<div>本文不构成投资建议。</div>{TIME}</main>
        <div><a href='/markets/456'><div>{OTHER}</div></a>
             <a href='/markets/123'><div>{NEWS}</div></a></div>"
    )
}

#[test]
fn dated_dispatch_uses_the_standalone_line_and_ignores_the_linked_feed() {
    let html = page(&format!("<div>  {NEWS} </div>"));
    for version in [html.clone(), html.replace("......", "…")] {
        let out = inspect(&version, PAGE, "zh-CN");
        assert_eq!(out.article.text, NEWS);
        assert!(out.links.is_empty());
    }
}

#[test]
fn a_teaser_or_metadata_alone_keeps_the_public_retry_available() {
    for body in [
        "",
        "<div>交易所公布本周钴库存……</div>",
        "<div>网上交易服务今天开放。</div>",
    ] {
        let html = format!(
            "<link rel='alternate' type='application/json' href='/wp-json/wp/v2/posts/123'>{}",
            page(body)
        );
        let out = inspect(&html, PAGE, "zh");
        assert!(out.article.text.is_empty(), "{}", out.article.text);
        assert_eq!(out.links, ["https://news.example/wp-json/wp/v2/posts/123"]);
    }
}

#[test]
fn dispatch_cannot_cross_a_visibility_or_access_boundary() {
    for attr in [
        "hidden",
        "aria-hidden='true'",
        "data-access='paid'",
        "class='related'",
        "class='promo'",
        "data-private='true'",
        "data-status='deleted'",
        "style='display:none'",
        "role='link'",
        "role=' LINK '",
        "role='button'",
        "data-href='/other'",
        "onclick='navigate()'",
        "data-visibility='private'",
        "data-visibility='members-only'",
        "data-visibility='Hidden'",
        "data-deleted='true'",
        "class='article-card'",
        "class='news-feed'",
        "data-target-url='/another'",
    ] {
        let html = page(&format!("<div>{NEWS}</div>")).replace("<main>", &format!("<main {attr}>"));
        assert!(inspect(&html, PAGE, "zh").article.text.is_empty(), "{attr}");
    }
}

#[test]
fn conflicting_page_identity_and_competing_copies_stay_empty() {
    let html = page(&format!("<div>{NEWS}</div>"));
    for extra in [
        "<meta name='description' content='different'>",
        "<meta property='og:title' content='different'>",
        "<meta name='TWITTER:TITLE' content='different'>",
        "<meta name='og:url' content='https://news.example/others'>",
        "<meta property='og:type' content='website'>",
        "<meta name='x' property='og:description' content='different'>",
        r#"<script type="application/ld+json">{"@type":"Article","headline":"Different"}</script>"#,
        "<meta property='og:description' content='different'>",
        "<link rel='canonical' href='/markets/456'>",
        "<meta name='access' content='members-only'>",
        "<meta name='visibility' content='private'>",
        "<meta property='article:published_time' content='2021-03-10T13:02:40Z'>",
        "<title>交易所公布本周钴库存......</title>",
        "<script type='application/ld+json'>{\"isAccessibleForFree\":false}</script>",
        "<h1>其他报道</h1>",
    ] {
        let output = inspect(&format!("{extra}{html}"), PAGE, "zh");
        assert!(
            output.article.text.is_empty(),
            "{extra} {:?}",
            output.article.text
        );
    }
    for ambiguous in [
        html.replace(TIME, ""),
        html.replace("name='description'", "name='description' hidden"),
        html.replace(TIME, &format!("{TIME}{TIME}")),
        html.replace(
            &format!(">{NEWS}</div>"),
            &format!("><span hidden>{NEWS}</span></div>"),
        ),
        html.replace(TIME, "2026-89-88 95:00:07"),
        html.replace(TIME, "<div hidden><time>2026-11-03 14:34:52</time></div>"),
        html.replace(
            TIME,
            "<div class='hidden'><time>2026-11-03 14:34:52</time></div>",
        ),
        html.replace(TIME, "<article><time>2026-11-03 14:34:52</time></article>"),
        html.replace(
            TIME,
            "<div role='button'><time>2026-11-03 14:34:52</time></div>",
        ),
        html.replace(TIME, "<script>2026-11-03 14:34:52</script>"),
        html.replace(
            TIME,
            "<div><time>2026-11-03 14:34:52<!--more-->Other news</time></div>",
        ),
        html.replace(
            TIME,
            "<a href='/other'><time>2026-11-03 14:34:52</time></a>",
        ),
        html.replace(
            &format!(">{NEWS}</div>"),
            &format!(">{NEWS}<!-- split -->continued</div>"),
        ),
        html.replace("<main>", &format!("<main><div>{NEWS}</div>")),
        html.replacen("交易所公布", "其他稿件", 1),
    ] {
        assert!(
            inspect(&ambiguous, PAGE, "zh").article.text.is_empty(),
            "{ambiguous}"
        );
    }
}

#[test]
fn a_public_brief_does_not_need_a_price_or_a_specific_script() {
    for (language, start, statement) in [
        (
            "zh",
            "当局公布货币政策",
            "当局公布货币政策决定，银行将维持基准利率不变。",
        ),
        (
            "en",
            "The central bank",
            "The central bank decided to leave its policy rate unchanged.",
        ),
        (
            "ko",
            "한국은행은 기준금리를",
            "한국은행은 기준금리를 현 수준으로 유지한다고 발표했다.",
        ),
    ] {
        let html = page(&format!("<div>{NEWS}</div>"))
            .replace("交易所公布本周钴库存......", &format!("{start}......"))
            .replace(NEWS, statement);
        assert_eq!(inspect(&html, PAGE, language).article.text, statement);
    }
}

#[test]
fn metadata_and_a_timestamp_do_not_turn_a_prompt_into_a_wire_brief() {
    for message in [
        "Sign up for our daily newsletter.",
        "This is not investment advice.",
    ] {
        let html = page(&format!("<div>{NEWS}</div>"))
            .replace(
                "交易所公布本周钴库存......",
                &format!("{}......", &message[..16]),
            )
            .replace(NEWS, message);
        assert!(
            inspect(&html, PAGE, "en").article.text.is_empty(),
            "{message}"
        );
    }
}
