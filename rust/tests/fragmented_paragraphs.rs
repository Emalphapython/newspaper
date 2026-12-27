use emalpha_newspaper::parse;

const BODY: &str = "<div class=paragraph><div>The country exported a record </div><strong><div>92 million euros</div></strong><div>, up from 85 million euros in the previous year, according to a new report from the trade ministry.</div></div>
<div></div>
<div class=paragraph><div>The largest destination for the country's exports was </div><strong><div>Germany</div></strong><div>. The country now ranks as the second largest exporter of these goods in Europe.</div></div>
<div class=paragraph><div>The value of goods imported from other countries grew by </div><strong><div>nine million euros</div></strong><div> compared with the previous year, according to the ministry.</div></div>";

fn page(body: &str) -> String {
    format!("<title>Record year for exports | Gazette</title><div><div><h1>Record year for exports</h1></div><div>{body}</div></div><div><h3>We welcome your comments but please remember to be respectful to the other readers and members of our community.</h3><h3>If you see any offensive messages, please send an email to the editors of this newspaper and we will investigate the issue.</h3><h3>You can sign up for free updates by entering your email address in the box below.</h3></div>")
}

#[test]
fn editor_text_runs_form_complete_paragraphs() {
    let body = parse(&page(BODY), "en").text;
    assert!(
        body.contains("a record 92 million euros, up from"),
        "{body}"
    );
    assert!(body.contains("Germany. The country"), "{body}");
    assert!(body.contains("nine million euros compared"), "{body}");
    assert!(!body.contains("comments"), "{body}");
}

#[test]
fn navigation_hidden_links_and_restricted_runs_stay_out() {
    let html = page(BODY);
    let linked = BODY
        .replace("<strong>", "<a href=/other><strong>")
        .replace("</strong>", "</strong></a>");
    assert!(!parse(&page(&linked), "en")
        .text
        .contains("92 million euros"));
    for tag in ["nav", "footer", "menu", "aside"] {
        let section = html
            .replace("</h1></div><div>", &format!("</h1></div><{tag}>"))
            .replace("</div></div><div><h3>", &format!("</{tag}></div><div><h3>"));
        assert!(
            !parse(&section, "en").text.contains("92 million euros"),
            "{tag}"
        );
    }
    for (from, to) in [
        ("<title>Record", "<title>Different"),
        ("</h1></div><div>", "</h1></div><div role=menu>"),
        ("</h1></div><div>", "</h1></div><div class=related>"),
        ("</h1></div><div>", "</h1></div><div class=paywall>"),
        ("class=paragraph", "class=paragraph data-status=deleted"),
        ("class=paragraph", "class=paragraph data-access=paid"),
        ("<strong>", "<strong hidden>"),
        ("<strong>", "<strong aria-hidden=true>"),
        ("<strong>", "<strong style='display:none'>"),
        ("<strong>", "<strong data-private=true>"),
        (
            "<title>",
            "<script type=application/json>{\"isAccessibleForFree\":false}</script><title>",
        ),
    ] {
        let candidate = html.replace(from, to);
        let text = parse(&candidate, "en").text;
        assert!(
            !text.contains("92 million euros") && !text.contains("nine million euros"),
            "{to}: {text}"
        );
    }
}
