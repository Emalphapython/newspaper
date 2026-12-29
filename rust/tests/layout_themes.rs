use emalpha_newspaper::parse;
const FIRST:&str="The bridge will reopen for the first time in three years after workers finished painting its towers on Monday.";
const LAST:&str="Traffic will resume in both directions at the weekend and the first bus will leave the station shortly after dawn.";
#[test]
fn layout_options_are_not_widgets() {
    for shell in [
        "<body class=widget-title-fill-and-border><article><div class='entry-content-wrap social-after-content'>BODY</div></article></body>",
        "<body><div class='body-wrapper float-menu float-sidebar'><div class=with-sidebar-wrapper><div class=with-sidebar-content><article>BODY</article></div></div></div></body>",
        "<!-- Yoast SEO Premium --><section class='vcv-content vcv-content--header-footer'><article>BODY</article></section>",
    ] {
        let page = shell.replace("BODY",&format!("<p>{FIRST}</p><p>{LAST}</p>"));
        assert_eq!(parse(&page,"en").text,format!("{FIRST}\n\n{LAST}"));
        if page.contains("Yoast") {
            assert!(parse(&page.replace("<!-- Yoast SEO Premium -->", "<div class=yoast-seo-premium></div>"),"en").text.is_empty());
        }
        for bad in ["hidden","class=paywall","class=premium","aria-hidden=true"] {
            assert_eq!(parse(&page.replace("<article>",&format!("<article {bad}>")),"en").text,"");
        }
    }
}
#[test]
fn compact_chinese_question() {
    let first="城市议会将在本周召开公开听证会，讨论新建大桥的具体施工计划以及施工期间公共汽车和其他交通工具应该如何调整其行驶路线，居民又该怎样安排出行？";
    let last="交通部门表示，市民可以通过社区服务中心了解更多关于新建大桥的项目进展以及施工期间即将实施的临时交通管制措施，相关工作人员也将协助居民制定新的出行计划。";
    let page=format!("<div class=layout-sm-ad><h1>新建大桥</h1><div class=main-content><p class=ai_tags_tips>Topics</p><p>{first}</p><p>{last}</p><p class=copyright-pc>All rights reserved.</p></div></div>");
    assert_eq!(parse(&page, "zh").text, format!("{first}\n\n{last}"));
}
#[test]
fn article_section_uses_breaks_instead_of_paragraphs() {
    let story = [FIRST, LAST, FIRST, LAST, FIRST, LAST].join("<br>");
    let page=format!("<section class='news menu article'><article><div class=text-box><p>{story}</p></div></article></section>");
    assert_eq!(parse(&page, "en").text, story.replace("<br>", "\n\n"));
    for bad in [
        page.replace("<br>", " "),
        page.replace("news menu article", "menu"),
        page.replace("<article>", "<article hidden>"),
        page.replace("<article>", "<article class=paywall>"),
    ] {
        assert_eq!(parse(&bad, "en").text, "");
    }
}

#[test]
fn line_breaks_in_an_editorial_column_preserve_reporting() {
    let facts = [
        "海晴市交通局今天宣布，兩條新的電動公車路線將於五月一日開始營運，連接火車站、圖書館、海濱公園與工業區。",
        "市議會經過三次公開討論後通過首年度營運預算，市府將從公共交通基金撥出四千二百萬元購買十二輛低地板電動公車。",
        "第一條路線從中央車站出發，沿晨光大道經過舊城區和兩所學校，最後抵達科學園區，單程時間預計為三十七分鐘。",
    ];
    let page=format!("<article><h1>海晴市增設兩條電動公車路線</h1><div class='entry-content-wrap social-after-content'><div class='entry-content'><p>{}</p></div></div></article>", facts.join("<br>"));
    assert_eq!(parse(&page, "zh").text, facts.join("\n\n"));
    for bad in [
        page.replace("<article>", "<article hidden>"),
        page.replace("entry-content-wrap ", ""),
        page.replace("<article>", "<article class='related'>"),
        page.replace("<br>", " "),
    ] {
        assert!(!parse(&bad, "zh").text.contains(facts[0]));
    }
}
