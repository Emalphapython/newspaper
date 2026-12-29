use emalpha_newspaper::parse;

fn wrapper(state: &str, content: &str) -> String {
    format!(
        "<body><form id='page' method='POST'>
        <div style='display:none'>{state}</div>
        <header><input type='search'><input type='submit'></header>
        <div><h1>European natural gas prices rise</h1></div>
        <div>{content}<p hidden>Draft balance, withheld.</p></div>
        <footer><p>Enter your phone number for special offers.</p></footer>
        </form></body>"
    )
}

const STATE: &str = "<input type='hidden' name='__EVENTTARGET'>
    <input type='hidden' name='__EVENTARGUMENT'>
    <input type='hidden' name='__VIEWSTATE'>";

#[test]
fn legacy_postback_with_an_unlabelled_state_block_keeps_visible_reporting() {
    for (lang, paragraphs) in [
        (
            "en",
            [
                "Gas prices rose as traders prepared for colder temperatures in the coming week.",
                "The exchange expects demand in the region to rise by 14 percent next month.",
                "Analysts said high inventories and lower exports helped limit the price increase.",
            ],
        ),
        (
            "ar",
            [
                "ارتفعت أسعار الغاز الطبيعي في أوروبا مع توقعات تراجع درجات الحرارة الأسبوع المقبل.",
                "توقعت شركة الطاقة زيادة الطلب بنسبة 14 بالمئة خلال الشهر المقبل.",
                "وقال المحللون إن وفرة المخزونات ساهمت في الحد من ارتفاع الأسعار في الأسواق.",
            ],
        ),
    ] {
        let prose = paragraphs
            .iter()
            .map(|p| format!("<p>{p}</p>"))
            .collect::<String>();
        let html = wrapper(STATE, &prose);
        let a = parse(&html, lang);
        assert_eq!(a.text, paragraphs.join("\n\n"));
        assert_eq!(
            parse(&html.replace("style='display:none'", ""), lang).text,
            a.text
        );
    }
}

#[test]
fn ordinary_forms_are_not_postback_layouts() {
    let text =
        "<p>The mayor said bridge construction will soon be funded by a new regional bond.</p>";
    let html = wrapper(STATE, text);
    for other in [
        html.replace("POST", "get"),
        html.replace("__VIEWSTATE", "token"),
        html.replace("__EVENTTARGET", "email"),
        html.replace("__EVENTARGUMENT", "submit"),
        html.replacen("type='hidden'", "type='text'", 1),
        html.replace("<div style", "<div class='signup' style"),
        html.replace("<form ", "<form hidden "),
        html.replace("<form ", "<form data-private='true' "),
        html.replace("<form ", "<form class='paywall' "),
        html.replace("<h1>", "<h3>").replace("</h1>", "</h3>"),
        html.replace("<body>", "<body><section>")
            .replace("</body>", "</section></body>"),
        wrapper(&format!("{STATE}<input type='email'>"), text),
        wrapper(&format!("{STATE}Sign up to continue"), text),
    ] {
        assert!(parse(&other, "en").text.is_empty(), "{other}");
    }
}

#[test]
fn postback_does_not_make_restricted_prose_or_state_values_public() {
    let story = "The trade balance rose by 25 percent last quarter after exports recovered.";
    let input = STATE.replace("name=", "value='secret form data' name=");
    let html = wrapper(
        &input,
        &format!("<p>{story}</p><div data-private='true'><p>The confidential balance fell significantly in the final audited figures.</p></div>"),
    );
    assert_eq!(parse(&html, "en").text, story);
}
