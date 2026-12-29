use emalpha_newspaper::{inspect, parse, parse_with_url};

// Reference bytes from Python's original.encode(codec).decode('utf-8', 'backslashreplace').
// Adjacent legacy bytes can happen to form valid UTF-8, leaving a mix of text and escapes.
const ZH_HEAD: &str = "银行公布企业贷款利率变化";
const ZH_BAD_HEAD: &str = r"\xd2\xf8\xd0й\xab\xb2\xbc\xc6\xf3ҵ\xb4\xfb\xbf\xee\xc0\xfb\xc2ʱ仯";
const ZH_BODY: &str = "银行今天公布了企业贷款的新利率，市场预计下个月资金成本将下降。";
const ZH_BAD_BODY: &str = r"\xd2\xf8\xd0н\xf1\xcc칫\xb2\xbc\xc1\xcb\xc6\xf3ҵ\xb4\xfb\xbf\xee\xb5\xc4\xd0\xc2\xc0\xfb\xc2ʣ\xac\xcaг\xa1Ԥ\xbc\xc6\xcf¸\xf6\xd4\xc2\xd7ʽ\xf0\xb3ɱ\xbe\xbd\xab\xcf½\xb5\xa1\xa3";
const KO_HEAD: &str = "지역 은행 대출 금리 인하";
const KO_BAD_HEAD: &str =
    r"\xc1\xf6\xbf\xaa \xc0\xba\xc7\xe0 \xb4\xeb\xc3\xe2 \xb1ݸ\xae \xc0\xce\xc7\xcf";
const KO_BODY: &str = "지역 은행은 이번 달부터 대출 금리를 낮춘다고 밝혔습니다. 이번 결정은 신규 고객에게도 적용됩니다.";
const KO_BAD_BODY: &str = r"\xc1\xf6\xbf\xaa \xc0\xba\xc7\xe0\xc0\xba \xc0̹\xf8 \xb4޺\xce\xc5\xcd \xb4\xeb\xc3\xe2 \xb1ݸ\xae\xb8\xa6 \xb3\xb7\xc3\xe1\xb4ٰ\xed \xb9\xe0\xc7\xfb\xbd\xc0\xb4ϴ\xd9. \xc0̹\xf8 \xb0\xe1\xc1\xa4\xc0\xba \xbdű\xd4 \xb0\xed\xb0\xb4\xbf\xa1\xb0Ե\xb5 \xc0\xfb\xbf\xeb\xb5˴ϴ\xd9.";

const URL: &str = "https://example.com/markets/new-rates";
const META: &str = r#"<meta http-equiv="Content-Type" content="text/html; charset=gb2312">"#;

fn story(meta: &str, title: &str, body: &str) -> String {
    format!(
        r#"<!doctype html><html lang="zh"><head>
 {meta}<title>{title}</title>
 <meta property="article:published_time" content="2026-12-08T16:20:00+08:00">
 </head><body><article><h1>{title}</h1><p>{body}</p>
 <p hidden>Hidden marketing copy must never be included in the recovered article body.</p>
 </article></body></html>"#
    )
}

#[test]
fn recover_declared_legacy_bytes_before_extracting_a_story() {
    for meta in [
        META,
        "<meta charset='GBK'>",
        "<meta charset=gb18030>",
        r#"<meta http-equiv="content-type" content="text/html; Charset = 'GB2312'">"#,
    ] {
        let damaged = story(meta, ZH_BAD_HEAD, ZH_BAD_BODY);
        let clean = story(meta, ZH_HEAD, ZH_BODY);
        let control = parse_with_url(&clean, URL, "zh");
        assert_eq!(control.title, ZH_HEAD);
        assert_eq!(control.text, ZH_BODY);
        assert!(control.publish_date.is_some());
        for actual in [
            parse(&damaged, "zh"),
            parse_with_url(&damaged, URL, "zh"),
            inspect(&damaged, URL, "").article,
        ] {
            assert_eq!(actual.title, ZH_HEAD);
            assert_eq!(actual.text, ZH_BODY);
            assert_eq!(actual.publish_date, control.publish_date);
            assert_eq!(actual.language, "zh");
            assert_eq!(actual.meta_lang.as_deref(), Some("zh"));
        }
    }
}

#[test]
fn prose_can_be_split_by_line_breaks_and_inline_emphasis() {
    for tag in ["div", "article", "section", "blockquote"] {
        let damaged = format!(
            "<head>{META}<title>{ZH_BAD_HEAD}</title></head><body><h1>{ZH_BAD_HEAD}</h1>\
             <{tag} class='article-body'>{ZH_BAD_BODY}<br><br><i>{ZH_BAD_BODY}</i></{tag}></body>"
        );
        let clean = damaged
            .replace(ZH_BAD_HEAD, ZH_HEAD)
            .replace(ZH_BAD_BODY, ZH_BODY);
        let control = parse(&clean, "zh");
        let result = parse(&damaged, "zh");
        assert!(control.text.contains(ZH_BODY), "{tag}");
        assert_eq!(result.title, ZH_HEAD, "{tag}");
        assert_eq!(result.text, control.text, "{tag}");
    }
}

#[test]
fn script_code_and_hidden_samples_are_not_prose_evidence() {
    for wrapper in [
        "script",
        "code",
        "pre",
        "template",
        "style",
        "aside",
        "nav",
        "div hidden",
        "div aria-hidden='true'",
    ] {
        let tag = wrapper.split_whitespace().next().unwrap();
        let example = format!("<{wrapper}><p>{ZH_BAD_BODY}</p></{tag}>");
        let html = story(
            META,
            ZH_BAD_HEAD,
            "The regional office has confirmed the latest estimates for consumer spending.",
        )
        .replace("</body>", &format!("{example}</body>"));
        let result = parse(&html, "en");
        let reference = parse(&html.replace(META, ""), "en");
        assert_eq!(result.title, reference.title, "{wrapper}");
        assert_eq!(result.text, reference.text, "{wrapper}");
    }
}

#[test]
fn korean_text_uses_the_declared_encoding_and_preserves_caller_language() {
    let markup = story("<meta charset='euc-kr'>", KO_BAD_HEAD, KO_BAD_BODY)
        .replace("lang=\"zh\"", "lang=\"ko\"");
    let got = parse(&markup, "en");
    assert_eq!(got.language, "en");
    assert_eq!(got.meta_lang.as_deref(), Some("ko"));
    assert_eq!(got.title, KO_HEAD);
    assert_eq!(got.text, KO_BODY);
}

#[test]
fn missing_ambiguous_or_unsupported_declarations_do_not_guess_an_encoding() {
    let ignore = story("", ZH_BAD_HEAD, ZH_BAD_BODY);
    let reference = parse(&ignore, "zh");
    assert!(reference.title.contains("\\x"));
    for metadata in [
        "",
        "<meta charset=utf-8>",
        "<meta charset=made-up>",
        "<!-- <meta charset=gb2312> -->",
        "<script>const label='<meta charset=gb2312>';</script>",
        "<meta property='og:description' content='text/html; charset=gb2312'>",
        "<meta charset=gb2312><meta charset=utf-8>",
        "<meta charset=windows-1252>",
        "<meta charset=gbk><meta http-equiv=content-type content='text/html; charset=big5'>",
    ] {
        let actual = parse(&story(metadata, ZH_BAD_HEAD, ZH_BAD_BODY), "zh");
        assert_eq!(actual.title, reference.title, "{metadata}");
        assert_eq!(actual.text, reference.text, "{metadata}");
    }
}

#[test]
fn ordinary_prose_and_literal_code_are_not_an_instruction_to_decode() {
    let code = r"Examples include \xd6\xd0\xce\xc4 in a code listing and \x3c in JavaScript. No markup can be created from these literals.";
    for (title, body) in [
        (
            r"An introduction to the byte sequence \xd6\xd0\xce\xc4 in legacy text",
            r"This example uses \xd6\xd0\xce\xc4 as a literal string in a programming manual. The four escape sequences are shown for comparison.",
        ),
        ("Reporting on the encoding of old documents", code),
        (ZH_BAD_HEAD, code),
        (ZH_HEAD, ZH_BODY),
        (
            ZH_BAD_HEAD,
            "The original report included a new inflation forecast based on the latest price data.",
        ),
    ] {
        let expected = parse(&story("", title, body), "en");
        let actual = parse(&story(META, title, body), "en");
        assert_eq!(actual.title, expected.title);
        assert_eq!(actual.text, expected.text);
    }
}

#[test]
fn partial_or_lossy_reconstruction_cannot_replace_an_article() {
    let page = story(META, ZH_BAD_HEAD, ZH_BAD_BODY);
    // GBK accepts a lone 0x80 for the euro sign. It is ambiguous between
    // multiple legacy encodings, so the conservative repair declines it.
    for tail in [
        r"\xff",
        r"\x81",
        r"\xe4\xb8\xad",
        r"\x3cscript\x3e",
        r"\\xd6\\xd0",
        r"\x80",
        r"\xqq",
    ] {
        let damaged = page.replace("</body>", &format!("<footer>{tail}</footer></body>"));
        let expected = parse(&damaged.replace(META, ""), "zh");
        let actual = parse(&damaged, "zh");
        assert_eq!(actual.title, expected.title, "{tail}");
        assert_eq!(actual.text, expected.text, "{tail}");
    }
}
