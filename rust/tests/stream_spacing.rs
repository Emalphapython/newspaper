use emalpha_newspaper::parse;

#[test]
fn complete_stream_restores_words_without_inserting_caption_or_changing_facts() {
    let lines = (0..12).map(|i| format!("The central bank issued report number {i} in the market with a forecast for the next year.")).collect::<Vec<_>>();
    let raw = lines.concat().replace(' ', "");
    let story = lines.join("</p><p>");
    let html = format!(
        r#"<title>Market report</title><script type="application/ld+json">{{"@type":"NewsArticle","headline":"Market report","articleBody":"{raw}"}}</script><body><!--$?--><template id="B:0"></template><!--/$--><div hidden id="S:0"><article><p>{story}</p></article></div><script>$RC("B:0","S:0")</script>"#
    );
    let expected = lines.join("\n\n");
    assert_eq!(parse(&html, "en").text, expected);
    let captioned = html.replacen(
        "</p>",
        "</p><p>Photograph of the central bank on Tuesday by our financial correspondent.</p>",
        1,
    );
    assert_eq!(parse(&captioned, "en").text, expected);
    for other in [
        html.replace("number 10 ", "number 99 "),
        html.replace("$RC", "$XX"),
    ] {
        assert_eq!(parse(&other, "en").text, raw);
    }
}

fn filing(lines: &[&str]) -> String {
    let raw = lines.concat().replace(' ', "");
    let sections = lines[1..].join("</p></section><section><p>");
    format!(
        r#"<title>Market report</title><script type="application/ld+json">{{"@type":"NewsArticle","headline":"Market report","articleBody":"{raw}"}}</script>
        <body><!--$?--><template id="B:0"></template><!--/$-->
        <div hidden id="S:0"><article><main>
        <section>{}</section><section></section><div>&zwnj;</div>
        <section><p>{sections}</p></section>
        </main></article></div><script>$RC("B:0","S:0")</script>"#,
        lines[0]
    )
}

#[test]
fn short_fields_and_numbered_amounts_keep_their_boundaries() {
    let lines = [
        "公司代號：3124",
        "1.本次買回股份的公告日期:115/12/28",
        "2.本次買回股份數量(股):1,601,000",
        "3.本次買回股份總金額(元):319,591,372",
        "4.本次平均每股買回價格(元):199.62",
        "5.已持有自己公司股份數量占公司已發行股份總數之比率(%):0.32",
    ];
    let html = filing(&lines);
    let styled = html
        .replace("199.62</p>", "<em>199.</em><strong>62</strong></p>")
        .replace("1,601,000</p>", "1,<span>601</span>,000</p>");
    let paragraphs = styled.replace("</p></section><section><p>", "</p><p>");
    let breaks = styled.replace("</p></section><section><p>", "<br>");
    for page in [&html, &styled, &paragraphs, &breaks] {
        assert_eq!(parse(page, "zh").text, lines.join("\n\n"));
    }
    for changed in [
        html.replace("199.62</p>", "199.63</p>"),
        html.replace("$RC(", "$XX("),
        html.replace("<p>3.", "<p hidden>3."),
        html.replace("<main>", "<main aria-hidden=true>"),
        html.replace("<section></section>", "<section>New amounts</section>"),
    ] {
        assert_eq!(parse(&changed, "zh").text, lines.concat());
    }
}

#[test]
fn visible_words_and_decimal_commas_survive_inline_emphasis() {
    let mut lines = [
        "La asociación comercial publicó los resultados de la bolsa local para el año 2026.",
        "1. Cantidad de acciones adquiridas durante el trimestre: 4.205.000",
        "2. Precio promedio de cada acción adquirida en el mercado: 28,45",
        "3. Porcentaje del capital social al cierre del ejercicio: 1,38",
    ];
    for header in [lines[0], "Bolsa 2026"] {
        lines[0] = header;
        let html = filing(&lines).replace("28,45</p>", "28,<mark>45</mark></p>");
        assert_eq!(parse(&html, "es").text, lines.join("\n\n"));
    }
}

#[test]
fn a_stream_summary_cannot_replace_the_report_that_follows() {
    let leads = [
        "The committee has announced a cut in borrowing costs.",
        "The change will take effect next month.",
    ];
    let raw = leads.concat().replace(' ', "");
    let facts = [
        "The central bank lowered its benchmark lending rate from 5.25% to 4.75%, marking its first reduction in three years.",
        "Officials said the decision was opposed by three of the nine members of the monetary policy committee, who cited persistent inflation.",
        "While the move will bring relief to borrowers, officials added that they did not expect to reduce rates again before July.",
    ];
    let body = facts.join("</p><p>");
    let html = format!(
        r#"<title>Market report</title><meta property="og:type" content="article">
        <script type="application/ld+json">{{"@type":"NewsArticle","headline":"Market report","articleBody":"{raw}"}}</script>
        <body><!--$?--><template id="B:0"></template><!--/$-->
        <div hidden id="S:0"><article><main><section><p>{}</p></section><section><p>{}</p></section><p>{body}</p></main></article></div>
        <script>$RC("B:0","S:0")</script>"#,
        leads[0], leads[1]
    );
    let text = emalpha_newspaper::parse_with_url(&html, "https://news.example/market", "en").text;
    for line in leads.into_iter().chain(facts) {
        assert!(text.contains(line), "{text}");
    }
}

#[test]
fn annual_figures_stay_separate_across_headings_and_table_cells() {
    for (first, second) in [("h2", "h3"), ("h3", "h4"), ("div", "div"), ("th", "td")] {
        let intro = "The company reported its annual earnings in millions of dollars.";
        let mut html = filing(&[
            intro,
            "2025",
            "120 million dollars",
            "2026",
            "40 million dollars",
        ]);
        let start = html.find("<section><p>2025").unwrap();
        let end = html.find("</main>").unwrap();
        let cells = format!(
            "<{first}>2025</{first}><{second}>120 million dollars</{second}>\
             <{first}>2026</{first}><{second}>40 million dollars</{second}>"
        );
        let fields = if first == "th" {
            format!("<table><tr>{cells}</tr></table>")
        } else {
            cells
        };
        html.replace_range(start..end, &format!("<section>{fields}</section>"));
        assert_eq!(
            parse(&html, "en").text,
            format!("{intro}\n\n2025\n\n120 million dollars\n\n2026\n\n40 million dollars")
        );
    }
}

#[test]
fn expanding_whitespace_must_not_preempt_a_later_retraction() {
    let a = "The central bank lowered its benchmark lending rate from 5.25% to 4.75%, marking its first reduction in three years.";
    let b = "Officials said the decision was opposed by three of the nine members of the monetary policy committee, who cited persistent inflation.";
    let c = "While the move will bring relief to borrowers, officials added that they did not expect to reduce rates again before July.";
    let d = "Correction. A spokesperson said on Friday that the decision had been reversed after the vote.";
    let raw = format!("{a}{b}").replace(' ', "");
    let html = format!(
        r#"<title>Market report</title><meta property="og:type" content="article">
        <script type="application/ld+json">{{"@type":"NewsArticle","headline":"Market report","articleBody":"{raw}"}}</script>
        <body><!--$?--><template id="B:0"></template><!--/$-->
        <div hidden id="S:0"><article><main><section><p>{a}</p></section><section><p>{b}</p></section><p>{c}</p><p>{d}</p></main></article></div>
        <script>$RC("B:0","S:0")</script>"#
    );
    let text = emalpha_newspaper::parse_with_url(&html, "https://news.example/market", "en").text;
    for line in [a, b, c, d] {
        assert!(text.contains(line), "{text}");
    }
}
