use emalpha_newspaper::parse;

#[test]
fn cited_table_notes_before_story_sections() {
    let intro = "The following prices were calculated using the company's latest price list for its annual plans.";
    let end = "The new plans are available from the start of the year to all current customers.";
    for link in [
        "<sup><a href='#ref'>1</a></sup>",
        "<a href='/guide'>insurance guide</a>.",
    ] {
        let html = format!("<article><figure><figcaption>Plans and prices for the year ahead</figcaption><div><table><tr><td>Basic</td><td>$25</td></tr></table></div><p>Each package includes the services in the previous one. These prices were checked against the latest rates on 30 October 2026. They apply to private customers only and exclude taxes and premium services. {link}</p></figure><section><h2>Why choose a new plan?</h2><p>{intro}</p><p>{end}</p></section></article>");
        let body = parse(&html, "en").text;
        assert!(body.contains("Each package includes"), "{body}");
    }
}

#[test]
fn a_footnote_number_does_not_turn_a_table_source_into_a_chart_row() {
    let note = "The prices come from the stock pages of the two branches.";
    let p = "The firm released its review of the local market on Monday morning.";
    let html=format!("<article><section><p>{p}</p><figure><figcaption>Local markets</figcaption><div><table><tr><td>Price</td><td>$25</td></tr></table></div><p>{note}<sup><a href='#ref'>4</a></sup></p></figure><p>{p}</p></section></article>");
    assert!(parse(&html, "en").text.contains(note));
}

const OPEN: &str =
    "The researchers compared fuel savings across both routes in their final report on the trial.";
const CLOSE: &str =
    "The operators will now publish weekly readings from every vehicle to support the review.";
const CAPTION: &str = "Measured fuel efficiencies by service";
const ROWS: &str = "Route Reduction Uptown 76.5% Crosstown 22%";
const NOTE: &str = "The first route saved 47.2% from braking and 29.3% from shorter stops.";

fn trial() -> String {
    format!("<article><section><p>{OPEN}</p><figure><figcaption>{CAPTION}</figcaption>\
        <div><table><thead><tr><th>Route</th><th>Reduction</th></tr></thead>\
        <tbody><tr><td>Uptown</td><td>76.5%</td></tr><tr><td>Crosstown</td><td>22%</td></tr></tbody></table></div>\
        <p>{NOTE}<sup><a href='#study'>8</a></sup></p></figure><p>{CLOSE}</p></section></article>")
}

#[test]
fn a_short_cited_note_explains_the_selected_table_without_changing_numbers() {
    for note in [NOTE, "The final mean fell to 0.45 in 2031."] {
        let html = trial().replace(NOTE, note);
        let expected = [OPEN, CAPTION, ROWS, note, CLOSE].join("\n\n");
        assert_eq!(parse(&html, "en").text, expected);
        let plain = html.replace("<sup><a href='#study'>8</a></sup>", "");
        assert_eq!(parse(&plain, "en").text, expected);
        let wrapped = format!("<body class='has-sidebar'>{html}</body>");
        assert_eq!(parse(&wrapped, "en").text, expected);
    }
}

#[test]
fn a_citation_must_not_turn_a_year_into_a_decimal_in_long_notes() {
    let note = "The reported reductions exclude the effects of maintenance closures on the first route and apply only to vehicles still operating in 2031.";
    assert_eq!(
        parse(&trial().replace(NOTE, note), "en").text,
        [OPEN, CAPTION, ROWS, note, CLOSE].join("\n\n")
    );
}

#[test]
fn a_terminal_citation_leaves_inline_prose_and_local_punctuation_intact() {
    for (lang, rendered, source) in [
        (
            "en",
            NOTE,
            "The first route saved <em>47.2%</em> from braking and 29.3% from shorter stops. ",
        ),
        (
            "zh",
            "第一条路线通过制动节省了47.2%。",
            "第一条路线通过制动节省了47.2%。",
        ),
        (
            "ur",
            "پہلے راستے پر 47.2 فیصد ایندھن کی بچت ہوئی۔",
            "پہلے راستے پر 47.2 فیصد ایندھن کی بچت ہوئی۔",
        ),
    ] {
        let html = trial().replace(NOTE, source);
        let expected = [OPEN, CAPTION, ROWS, rendered, CLOSE].join("\n\n");
        assert_eq!(parse(&html, lang).text, expected, "{lang}");
    }
}

#[test]
fn a_citation_cannot_authorize_a_hidden_or_unrelated_table_note() {
    for html in [
        trial().replace("</div><p>", "</div><p hidden>"),
        trial().replace("</div><p>", "</div><p class='related'>"),
        trial().replace("</div><p>", "</div><p class='recommended'>"),
        trial().replace("</div><p>", "</div><p role='comment'>"),
        trial().replace("</div><p>", "</div><p data-post-url='/another-story'>"),
        trial().replace("<article>", "<article data-post-url='/another-story'>"),
        trial().replace("</div><p>", "</div><p data-story-url='/another-story'>"),
        trial().replace("</div><p>", "</div><p data-publication-status='draft'>"),
        trial().replace("</div><p>", "</div><p data-access='private'>"),
        trial().replace("</div><p>", "</div><p style='display:none'>"),
        trial().replace(
            "</div><p>",
            "</div><p style='text-decoration:line-through'>",
        ),
        format!("<style>figure p {{display:none}}</style>{}", trial()),
        trial().replace("<figure>", "<figure aria-hidden='true'>"),
        trial().replace("<table>", "<table hidden>"),
        trial().replace("<table>", "Fallback<table hidden>"),
        trial().replace("<tbody>", "<tbody hidden>"),
        trial().replace("<table>", "<table data-post-url='/another-story'>"),
        trial().replace("<sup>", "<sup data-story-url='/another-story'>"),
        format!("<style>figure table {{display:none}}</style>{}", trial()),
        trial().replace("#study", "https://example.org/offer"),
        trial().replace("#study", "# "),
        trial().replace(">8</a>", ">Buy</a>"),
        trial().replace("</sup>", "<a href='/offer'></a></sup>"),
        trial().replace("</sup>", "</sup> more text"),
        trial().replace("47.2%", "<span hidden>−</span>47.2%"),
        trial().replace("47.2%", "<del>47.2%</del>"),
        trial().replace("47.2%", "4<em>7.2%</em>"),
        trial().replace("47.2%", "4<sup>7</sup>.2%"),
        trial().replace("47.2%", "<a href='/offer'>47.2%</a>"),
        trial().replace("<div><table>", "<div><table role='presentation'>"),
        format!(r#"<meta name="access" content="private">{}"#, trial()),
        format!(
            r#"<script type="application/ld+json">{{"@type":"NewsArticle","isAccessibleForFree":false}}</script>{}"#,
            trial()
        ),
    ] {
        let text = parse(&html, "en").text;
        assert!(text.contains(OPEN) && text.contains(CLOSE), "{html} {text}");
        assert!(!text.contains("The first route saved"), "{html} {text}");
    }
}

#[test]
fn a_repeated_table_cannot_lend_its_note_to_another_story() {
    let article = trial();
    let selected = article.replace(
        &format!("<p>{NOTE}<sup><a href='#study'>8</a></sup></p>"),
        "",
    );
    let (_, figure) = article.split_once("<figure>").unwrap();
    let (figure, _) = figure.split_once("</figure>").unwrap();
    let html = format!("{selected}<article><figure>{figure}</figure></article>");
    assert_eq!(
        parse(&html, "en").text,
        [OPEN, CAPTION, ROWS, CLOSE].join("\n\n")
    );
    let html = format!("{article}<article><figure>{figure}</figure></article>");
    assert_eq!(
        parse(&html, "en").text,
        [OPEN, CAPTION, ROWS, NOTE, CLOSE].join("\n\n")
    );
}
