use emalpha_newspaper::parse;

#[test]
fn public_book_details_precede_description() {
    let row = |icon: &str, label: &str, value: &str| {
        format!("<div class='flex justify-between'><span><svg class='lucide-{icon}'><title>icon</title></svg>{label}</span><span>{value}</span></div>")
    };
    let fields = [
        row("globe", "Language", "English"),
        row("calendar", "Published", "2018"),
        row("hash", "Subject", "<a href='/law'>Browse related books</a>"),
        row("book-open", "Pages", "160 pages"),
    ]
    .join("");
    let html=format!("<main><div><div class='bg-card'>{fields}</div><p class='text-muted-foreground'>The library has made the title page and contents available to the public for review.</p></div><p>The dissertation covers the development of legal regulations for free economic zones in the country.</p></main>");
    let body = parse(&html, "en").text;
    assert!(
        body.contains("Language English\n\nPublished 2018\n\nPages 160 pages\n\nThe library"),
        "{body}"
    );
    assert!(!body.contains("icon"));
    assert!(!body.contains("Browse related books"));
    for bad in [
        html.replace("<span>160", "<span hidden>160"),
        html.replace("<span>160", "<span><a href='/'>160</a>"),
        html.replace("class='bg-card'", "class='bg-card related'"),
        html.replace("book-open", "shopping-cart"),
    ] {
        assert!(!parse(&bad, "en").text.contains("160 pages"));
    }
}
