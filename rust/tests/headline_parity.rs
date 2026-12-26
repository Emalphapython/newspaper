use emalpha_newspaper::parse;

#[test]
fn remove_taxonomy_when_heading_and_metadata_agree_on_the_story() {
    let html = "<title>공공 주택 공급 속도 &lt; 부동산 &lt; 경제 - 매일소식</title><meta property='og:title' content='공공 주택 공급 속도 - 매일소식'><h1>공공 주택 공급 속도</h1>";
    assert_eq!(parse(html, "ko").title, "공공 주택 공급 속도 - 매일소식");
}
#[test]
fn do_not_truncate_a_heading_at_the_shared_metadata_prefix() {
    let lead = "KBANK คาดกรอบบาทสัปดาห์หน้า 33.80-34.50 จับตาประชุม";
    let full = format!("{lead} กนง.-ราคาทอง-ตัวเลขเศรษฐกิจสหรัฐ");
    let html=format!("<title>{lead} | Bulletin</title><meta property='og:title' content='{lead}'><h1>{full}</h1>");
    assert_eq!(parse(&html, "th").title, full);
}
#[test]
fn retry_keeps_the_metadata_corroborated_visible_heading() {
    let title = "Currency report EUR/PLN moves lower this week";
    let html=format!("<title>{title}</title><meta property='og:title' content='{title}'><div class='has-side-ads has-sidebar-content'><main><h1>{title}</h1><section class='article-body'><p>The central bank released its latest report on Wednesday morning after the latest discussions over the future of the economy.</p><p>The latest results for the region showed a sharp fall in the currency at the end of the previous reporting period.</p></section></main></div>");
    assert_eq!(parse(&html, "en").title, title);
}
#[test]
fn honor_complete_arabic_heading_despite_combining_marks() {
    let heading = "«مو بس وظيفة ومكتب».. 8557 مواطناً ومواطنة في ميادين العمل الحرفي";
    let html=format!("<title>مو بس وظيفة ومكتب 8557 مواطنا ومواطنة في</title><meta property='og:title' content='مو بس وظيفة ومكتب 8557 مواطنا ومواطنة في ميادين العمل الحرفي'><h1>{heading}</h1>");
    assert_eq!(parse(&html, "ar").title, heading);
}

#[test]
fn both_metadata_fields_stop_at_different_words_in_the_heading() {
    let lead = "TTB ดัน ME save โต 30% ใน 3 เดือน กอง ES-ULTIMATE GA Series ทะลุ 5";
    let og = format!("{lead} หมื่นล้าน");
    let full = format!("{og} ตอบโจทย์ลูกค้าเงินล้านบริหารสภาพคล่องควบคู่ลงทุน");
    let html = format!(
        "<title>{lead} | Bulletin</title><meta property='og:title' content='{og}'><h1>{full}</h1>"
    );
    assert_eq!(parse(&html, "th").title, full);
    assert_eq!(
        parse(&html.replace("content='TTB", "content='Other"), "th").title,
        lead
    );
}

#[test]
fn preserve_delimiters_inside_a_confirmed_heading() {
    for (heading, suffix) in [
        (
            "Central bank reports earnings of 5 million/day",
            " : Bulletin",
        ),
        ("Central bank announces decision | Report", " | Bulletin"),
    ] {
        let html = format!("<title>{heading}{suffix}</title><h1>{heading}</h1>");
        assert_eq!(parse(&html, "en").title, heading);
    }
}

#[test]
fn repeated_metadata_with_a_section_label_keeps_legacy_headline() {
    let headline = "Production at the new electronics plant has doubled this year";
    let title = format!("{headline} | Explained | Daily News");
    let html=format!("<title>{title}</title><meta property='og:title' content='{title}'><h1>{headline} | Explained</h1>");
    assert_eq!(parse(&html, "en").title, headline);
}

#[test]
fn repeated_branded_title_tolerates_extra_metadata_spaces() {
    let html = "<title>Stocks under ₹100 | Targets | Daily News</title><meta property='og:title' content='Stocks under  ₹100 | Targets | Daily News'><h1>Stocks under ₹100 | Targets</h1>";
    assert_eq!(parse(html, "en").title, "Stocks under ₹100");
}

#[test]
fn double_escaped_quotes_confirm_the_headline_before_breadcrumbs() {
    let html = "<title>&quot;시장안정프로그램 연장&quot; &lt; 채권/외환 &lt; 기사본문 - 뉴스</title><meta property='og:title' content='&amp;quot;시장안정프로그램 연장&amp;quot;'>";
    assert_eq!(parse(html, "ko").title, "\"시장안정프로그램 연장\"");
    assert_eq!(
        parse(
            &html.replace("content='&amp;quot;", "content='Other "),
            "ko"
        )
        .title,
        "\"시장안정프로그램 연장\" < 채권/외환 < 기사본문"
    );
}
