use emalpha_newspaper::parse;
const A:&str="省分公司召开专题会议，各地分支机构通过视频参加了讨论。与会代表介绍了今年以来的主要工作和明年的计划，并提出了新的业务协同目标。";
fn sample() -> String {
    format!("<div class='content Sidebar'><div><h1>全省工作会议</h1><div>{}<p>免责声明：这里是转载声明。</p></div></div></div>",(1..=6).map(|i|format!("<p>{i}月，{A}</p>")).collect::<String>())
}
#[test]
fn main_column_inside_layout_with_sidebar() {
    let html = sample();
    let text = parse(&html, "zh").text;
    assert!(
        text.contains("1月") && text.contains("6月") && !text.contains("免责声明"),
        "{text}"
    );
    for x in [
        html.replace("content Sidebar", "Sidebar"),
        html.replace("<div>", "<div hidden>"),
        html.replace("<div>", "<div data-access='premium'>"),
        html.replace("<h1>", "<h1>Other</h1><h1>"),
    ] {
        assert!(parse(&x, "zh").text.is_empty());
    }
}
#[test]
fn sharing_shell_around_declared_body() {
    let p="정부가 23일 174개 기관의 지방 이전을 추진하는 계획을 발표했다. 가장 이목이 집중된 한국은행은 세종으로 가게 됐다.";
    let html=format!("<article><div itemprop='articleBody'><div class='entry-content'><div id='theme_social_sharing'><div id='theme_contents'><p>{p}</p><p>{p}</p><p>{p}</p></div><div class='share'>Unwanted</div></div></div></div></article>");
    let t = parse(&html, "ko").text;
    assert!(t.contains("174") && !t.contains("Unwanted"), "{t}");
}

const LEAD: &str =
    "O banco aprovou mais de seis bilhões de reais em crédito para a indústria farmacêutica.";
const END: &str =
    "Os contratos vão financiar a produção de vacinas e a modernização de sete fábricas.";
const PROFILE: &str = "O autor estudou jornalismo e trabalha na redação desde a criação do jornal.";
const SHARE: &str = "Compartilhe esta notícia com os seus contatos nas redes sociais.";

fn sharing_layout(class: &str, column: &str, tools: &str, reverse: bool) -> String {
    let text = format!(
        "<div class='{column}'><p>{LEAD}</p>
        <div class='share'><p>{SHARE}</p></div><p>{END}</p></div>"
    );
    let row = if reverse {
        format!("{tools}{text}")
    } else {
        format!("{text}{tools}")
    };
    format!(
        "<main><article><header><h1>Novos investimentos na indústria</h1></header>
        <div class='{class}'>{row}</div></article>
        <div class='author-bio'><p>{PROFILE}</p></div></main>"
    )
}

#[test]
fn the_share_rail_and_the_report_are_separate_columns() {
    for (class, column, tools) in [
        (
            "grid__social_article",
            "content__text_body",
            "<div><ul id='links-social-fixed'><li><a href='/mail'>Email</a></li></ul></div>",
        ),
        (
            "article-share-and-body",
            "article-body",
            "<share-button-set></share-button-set>",
        ),
        (
            "story_and_share",
            "post__body",
            "<div class='share-buttons'><button>Send</button></div>",
        ),
        (
            "story_with_share",
            "post__body",
            "<div class='share-buttons'><button>Send</button></div>",
        ),
        (
            "post-social",
            "post__body",
            "<div class='share-buttons'><p>Compartilhe esta notícia com os seus contatos nas redes sociais.</p><button>Send</button></div>",
        ),
    ] {
        for reverse in [false, true] {
            let html = sharing_layout(class, column, tools, reverse);
            assert_eq!(
                parse(&html, "pt").text,
                format!("{LEAD}\n\n{END}"),
                "{class}"
            );
        }
    }
}

#[test]
fn a_sharing_widget_cannot_promote_unrelated_or_restricted_text() {
    // "with-share" is already an explicit layout suffix. Use an ambiguous
    // compound here to test the separate control and article columns.
    let page = sharing_layout(
        "story_and_share",
        "post__body",
        "<share-button-set></share-button-set>",
        true,
    );
    for html in [
        page.replace("story_and_share", "share-buttons"),
        page.replace("story_and_share", "story_and_share ad"),
        page.replace("story_and_share", "story_and_share_related"),
        page.replace("post__body", "story-links"),
        page.replace("post__body", "post__body related"),
        page.replace("<article>", "<article data-private='true'>"),
        page.replace(
            "class='post__body'",
            "data-access='paid' class='post__body'",
        ),
        page.replace("class='post__body'", "hidden class='post__body'"),
        page.replace(
            "class='story_and_share'",
            "data-sponsored='true' class='story_and_share'",
        ),
        page.replace("share-button-set", "div").replace(
            "</div><div class='post__body'",
            &format!("<p>{SHARE}</p></div><div class='post__body'"),
        ),
    ] {
        let t = parse(&html, "pt").text;
        assert!(!t.contains(LEAD) && !t.contains(END), "{html}");
    }
}

#[test]
fn sharing_tools_beside_a_semantic_column() {
    let html = sharing_layout(
        "social-article",
        "prose",
        "<div class='tools share-buttons'><p>Send this article to a friend.</p></div>",
        false,
    )
    .replace("class='prose'", "itemprop='articleBody'");
    assert_eq!(parse(&html, "pt").text, format!("{LEAD}\n\n{END}"));
}
#[test]
fn completed_story_in_nested_layout_table() {
    let p="กนง.มีมติเอกฉันท์คงอัตราดอกเบี้ยนโยบายที่ 1% พร้อมคาดเศรษฐกิจไทยปี 69 โต 2.5% ปี 70 ขยายตัว 2.4% ก่อนเร่งเป็น 2.6% ในปี 71";
    let html = format!(
        r#"<main><!--$?--><template id="B:0"></template></main><div hidden id="S:0"><article><h1>รายงาน</h1><article data-t-area="article_body"><table><tr><td><table><tr><td>{}</td></tr></table></td></tr></table></article></article></div><script>$RC("B:0","S:0")</script><dialog data-paywall id="paywall-title">Unrelated</dialog>"#,
        format!("<p>{p}</p>").repeat(5)
    );
    assert!(parse(&html, "th").text.contains("2.5%"));
    for h in [
        html.replace("$RC", "ignored"),
        html.replace("data-t-area", "data-access='paid' data-t-area"),
        html.replace("<td>", "<td hidden>"),
    ] {
        assert!(parse(&h, "th").text.is_empty());
    }
}

#[test]
fn completed_public_page_behind_loading_shell() {
    let p="The Bank voted to keep interest rates unchanged and revised its projection for growth in the coming year.";
    let html = format!(
        r#"<platform-shell app-id="news" style="visibility:hidden"><div data-platform-shell-fallback aria-hidden="true"></div><div data-platform-shell-page><main><!--$?--><template id="B:0"></template></main></div></platform-shell><div hidden id="S:0"><article><h1>Interest rates</h1><article data-t-area="article_body"><table><tr><td><table><tr><td>{}</td></tr></table></td></tr></table></article></article></div><script>$RC("B:0","S:0")</script><dialog data-paywall id="paywall-title">Unrelated</dialog>"#,
        format!("<p>{p}</p>").repeat(5)
    );
    assert!(parse(&html, "en").text.contains("revised"));
    for h in [
        html.replace("visibility:hidden", "display:none"),
        html.replace("$RC", "unknown"),
        html.replace("app-id", "data-access='paid' app-id"),
        html.replace(
            "data-platform-shell-page",
            "hidden data-platform-shell-page",
        ),
    ] {
        assert!(parse(&h, "en").text.is_empty());
    }
}
