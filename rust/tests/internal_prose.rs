use emalpha_newspaper::parse;

const OPEN: &str = "The state changed how payments are made over the holiday and how builders count the days remaining.";
const END: &str = "The rest of the year will be different for people who have already started the work on their homes.";

#[test]
fn sentence_with_long_source_url() {
    let url = format!("https://example.org/{}", "long-source-title-".repeat(8));
    let html = format!("<article><p>{OPEN}</p><p>{END} <a href='{url}'>{url}</a></p><p>See also <a href='{url}'>{url}</a></p><p>{OPEN}</p></article>");
    let text = parse(&html, "en").text;
    assert!(text.contains(END), "{text}");
    assert!(!text.contains("See also"));
}

#[test]
fn opening_section_before_ad_break() {
    let html = format!("<div class='post-prose'><div><div><p>{OPEN}</p><p>Payments start in July.</p><p>{END}</p></div><div class='ad-slot'>Advertisement</div></div><div>{}</div></div>",format!("<p>{END}</p>").repeat(10));
    assert!(parse(&html, "en")
        .text
        .starts_with(&format!("{OPEN}\n\nPayments start in July.\n\n{END}")));
}

#[test]
fn short_chinese_comparison_details() {
    let html = format!("<article><p>{OPEN}</p><div><div class='param-card'><div class='param-card-desc'>胶刷和切割结构可以减少清理毛发的频率。</div></div></div><div class='match-list'><div class='match-row'><div class='match-body'><b>长辈用户</b>：选1500-2500元一键启动简版机器</div></div></div><p>{END}</p></article>");
    let text = parse(&html, "zh").text;
    assert!(text.contains("胶刷和切割结构"), "{text}");
    assert!(text.contains("1500-2500元"), "{text}");
}

#[test]
fn inline_list_tails_appear_once() {
    let html = format!("<article><p>{OPEN}</p><ul><li><strong>Energía:</strong> suministro de uranio.</li><li><strong>Redes:</strong> redes 5G y 6G.</li></ul><p>{END}</p></article>");
    let text = parse(&html, "es").text;
    assert_eq!(text.matches("suministro de uranio.").count(), 1);
    assert_eq!(text.matches("redes 5G y 6G.").count(), 1);
}
