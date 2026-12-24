use emalpha_newspaper::parse;

#[test]
fn urdu_full_stop_keeps_reporting_outside_semantic_markup() {
    let paragraphs = [
        "مقامی تاجروں نے کہا ہے کہ بجلی کی قیمت میں اضافے سے چھوٹی صنعتوں کو شدید مشکلات کا سامنا ہے۔",
        "کارخانے کے مالکان کے مطابق گزشتہ تین ماہ کے دوران خام مال کی قیمت میں بیس فیصد اضافہ ہوا ہے۔",
        "کارکنوں کے نمائندوں نے حکومت سے کہا ہے کہ روزگار کے تحفظ کے لیے فوری اقدامات کیے جائیں۔",
        "کمیٹی نے جمعرات سے بجلی کے نرخوں میں دس فیصد کمی کا اعلان کیا ہے۔",
    ];
    for mark in ['.', '۔'] {
        let expected = paragraphs.join("\n\n").replace('۔', &mark.to_string());
        let body = expected.replace("\n\n", "</p><p>");
        let page = format!(
            "<div><p>{body}</p></div><aside><a href='/other'>مزید خبریں یہاں پڑھیں۔</a></aside>"
        );
        assert_eq!(parse(&page, "").text, expected);
    }
}
