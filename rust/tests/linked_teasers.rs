use emalpha_newspaper::parse;
#[test]
fn linked_headline_teasers_cannot_outvote_the_report() {
    let report="کراچی میں تیل کی فروخت سے فوج کو سالانہ اربوں ڈالر کی آمدنی ہوتی ہے۔ اس رپورٹ میں کہا گیا ہے کہ ملک کی آمدنی کا ایک بڑا حصہ فوج کو دیا گیا ہے۔".repeat(5);
    let cards=(1..12).map(|i| format!("<li><h2><a href='/story/{i}'>دیگر خبریں {i}</a></h2><p>دبئی میں آسٹریلیا کے سب سے بڑے ادارے نے آج اپنی رپورٹ میں ایک بڑا فیصلہ سنا دیا ہے۔ {i}...</p></li>")).collect::<String>();
    let html=format!("<div><h1>تیل کی فروخت سے آمدنی</h1><div><p>{report}</p></div><div><ul>{cards}</ul></div></div>");
    assert_eq!(parse(&html, "ur").text, report);
}
