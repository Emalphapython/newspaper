use emalpha_newspaper::parse;

const FIRST: &str = "The city council has agreed to open the new park to the public this summer after a long debate.";
const LAST: &str =
    "The park will have a new playground and a footpath to the town centre when it opens in July.";

#[test]
fn short_visible_text_does_not_mask_the_article_column() {
    for layout in [
        "<article><div class='social-after-content entry-content-wrap'><div class=entry-content>BODY</div></div></article>",
        "<article><div class=col-ad-300><div class=post--body>BODY</div></div></article>",
        "<article><div class='ecom-ad-content io-article-body'>BODY</div></article>",
        "<div class=c-page-sticky-ads><div class=c-page-sticky-ads__item><p>Advertisement</p></div><h1>City news</h1><article>BODY</article></div>",
        "<div class=post-with-sticky-share><article><div class=body-description>BODY</div></article></div>",
    ] {
        let page = format!("<p>Updated on Monday.</p>{layout}").replace("BODY", &format!("<p>{FIRST}</p><div class=ad><p>Advertisement</p></div><p>{LAST}</p>"));
        let visible = parse(&page,"en").text;
        assert!(visible.contains(FIRST) && visible.contains(LAST));
        let slot=page.replace("class=ad>", "class=ad data-ad-slot='inline'>").replace("class=c-page-sticky-ads__item>","class=c-page-sticky-ads__item data-ad-slot='top'>");
        let text = parse(&slot, "en").text;
        assert!(text.contains(&format!("{FIRST}\n\n{LAST}")), "{layout}: {text}");
        assert!(!text.contains("Advertisement"));
        for attr in ["hidden", "aria-hidden=true", "class=related", "class=paywall", "class=premium", "style='display:none'"] {
            let hidden = page.replace("<article>", &format!("<article {attr}>"));
            assert!(!parse(&hidden, "en").text.contains(FIRST), "{layout} {attr}");
        }
    }
}

#[test]
fn standalone_slots_cannot_supply_a_story() {
    for token in [
        "social-after-content",
        "col-ad-300",
        "ecom-ad-content",
        "c-page-sticky-ads",
        "post-with-sticky-share",
    ] {
        let page = format!("<article><p>Updated on Monday.</p><div class='{token}'><p>{FIRST}</p><p>{LAST}</p></div></article>");
        let slot = page.replace("<div ", "<div data-ad-slot='box' ");
        assert_eq!(parse(&slot, "en").text, "Updated on Monday.", "{token}");
        let visible = parse(&page, "en").text;
        if token.contains("share") || token.contains("social") {
            assert_eq!(visible, "Updated on Monday.", "{token}");
        } else {
            assert_eq!(visible, format!("{FIRST}\n\n{LAST}"), "{token}");
        }
    }
}
