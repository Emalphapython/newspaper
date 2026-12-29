use emalpha_newspaper::parse;

#[test]
fn article_layouts_with_ad_columns() {
    let first="The bridge will reopen for the first time in three years after workers finished painting its towers on Monday.";
    let last="Traffic will resume in both directions at the weekend and the first bus will leave the station shortly after dawn.";
    let prose = format!("<p>{first}</p><p>{last}</p>");
    for shell in [
        "<div class='article__main'><div><div class='layout_ad_wrapper'><div itemprop=articleBody>PROSE</div></div></div></div>",
        "<article><div class='news-ads-sidebar-sticky-container'><div class=main-content><div itemprop=articleBody>PROSE</div></div></div></article>",
        "<div class='story-sm-ad'><h1>Bridge reopens</h1><div class='main-content'>PROSE</div></div>",
    ] {
        let page=shell.replace("PROSE",&prose);
        assert_eq!(parse(&page,"en").text,format!("{first}\n\n{last}"));
        for condition in ["hidden","aria-hidden=true","id=promo","id=related","id=paywall","style='display:none'"] {
            assert_eq!(parse(&page.replace("<div class=", &format!("<div {condition} class=")), "en").text,"");
        }
        assert_eq!(parse(&shell.replace("PROSE",&format!("<p>{first}</p>")), "en").text,first);
    }
    for class in ["ad", "ad-slot"] {
        let page = format!(
            "<div class='{class}'><h1>Offer</h1><div class='main-content'>{prose}</div></div>"
        );
        assert_eq!(parse(&page, "en").text, format!("{first}\n\n{last}"));
        assert!(parse(
            &page.replacen("<div ", "<div data-ad-slot='rail' ", 1),
            "en"
        )
        .text
        .is_empty());
    }
    for class in ["sidebar", "promo-sm-ad", "related-sm-ad"] {
        assert_eq!(parse(&format!("<div class='{class}'><h1>Offer</h1><div class='main-content'>{prose}</div></div>"),"en").text,"");
    }
}

#[test]
fn thai_prose_does_not_require_ascii_sentence_terminators() {
    let first = "สะพานข้ามแม่น้ำจะเปิดให้ประชาชนใช้งานได้อีกครั้งในเช้าวันจันทร์หลังจากปิดซ่อมแซมมาหลายเดือน";
    let last = "รถโดยสารประจำทางจะกลับมาใช้เส้นทางเดิมและเริ่มให้บริการตั้งแต่เวลาเช้าตรู่ของวันเดียวกัน";
    let story = format!("<article><div class='news-ads-sidebar-sticky-container'><div itemprop=articleBody><p>{first}</p><p>{last}</p></div></div></article>");
    assert_eq!(parse(&story, "th").text, format!("{first}\n\n{last}"));
    assert_eq!(
        parse(&story.replace("news-ads", "related-ads"), "th").text,
        ""
    );
}
