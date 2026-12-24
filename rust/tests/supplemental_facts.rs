use emalpha_newspaper::parse;

const LEAD: &str = "The regional government announced a plan to expand the rail network after a year of consultation with the public.";
const END: &str = "The company will begin work on the first of the new services in the spring and plans to complete the work in two years.";
const CAP: &str = "Construction of the station on the western line began on the fifth of November.";

#[test]
fn visible_photo_facts() {
    let images = [
        format!("<div><div><img src='photo'><span class='figure-caption'>{CAP}</span></div></div>"),
        format!("<figure><figcaption><div><div class='Photo_caption__xyz'>{CAP}</div></div></figcaption></figure>"),
    ];
    for media in images {
        let html = format!("<div class='article-body'><p>{LEAD}</p>{media}<p>{END}</p></div>");
        assert_eq!(parse(&html, "en").text, format!("{LEAD}\n\n{CAP}\n\n{END}"));
        assert!(!parse(
            &html.replace(&media, &format!("<div hidden>{media}</div>")),
            "en"
        )
        .text
        .contains(CAP));
    }
}

#[test]
fn compact_rows() {
    for row in [
        "<ul><li><div><span>Western rail pass, $23.</span></div></li></ul>",
        "<dl><div><dt>Western rail pass</dt> <dd>$23</dd></div></dl>",
    ] {
        let html = format!("<article><p>{LEAD}</p>{row}<p>{END}</p></article>");
        let body = parse(&html, "en").text;
        assert!(body.contains("$23"), "{body}");
    }
}

#[test]
fn separate_text_cards() {
    let card = |s: &str| {
        format!("<div class='arr--story-page-card-wrapper'><div><div data-test-id='text' class='arr--text-element'><p>{s}</p></div></div></div>")
    };
    let html = format!(
        "<div>{}<div hidden>{}</div>{}</div>",
        card(LEAD),
        card(CAP),
        card(END)
    );
    assert_eq!(parse(&html, "en").text, format!("{LEAD}\n\n{END}"));
}
