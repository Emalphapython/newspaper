use emalpha_newspaper::parse_with_url;

const ADDRESS: &str = "https://news.example/ports/announcements/43";
const REPORT: &str = "Freight traffic will go through a different terminal from Friday, following the agreement signed on Tuesday. Temporary permits will be issued at the gate for another six weeks.";
fn page(heading: &str, brand: &str, text: &str) -> String {
    let branded = format!("{heading} | {brand}");
    let item = serde_json::json!({
        "@context":"https://schema.org","@type":"NewsArticle",
        "headline":heading,"url":ADDRESS, "articleBody":text,
        "mainEntityOfPage":{"@type":"WebPage","@id":ADDRESS},
        "publisher":{"@type":"Organization","name":brand}
    });
    format!(
        r#"<head><title>{branded}</title>
        <link rel="canonical" href="{ADDRESS}">
        <meta property="og:title" content="{branded}">
        <meta property="og:url" content="{ADDRESS}">
        <meta property="og:type" content="article">
        <script type="application/ld+json">{item}</script></head>
        <body><main style="visibility:hidden;height:100vh"><h1>{heading}</h1>
        <p>Unrelated copy that was never published outside the hidden page.</p></main></body>"#
    )
}
fn body(html: &str) -> String {
    parse_with_url(html, ADDRESS, "en").text
}

#[test]
fn a_verified_publisher_suffix_preserves_the_editorial_headline() {
    for (heading, brand, lang, text) in [
        ("Port authorities approve the change | What happens next","Evening Post","en",REPORT),
        ("Nuevas ayudas al transporte | En detalle","Diario del Sur","es","El consejo aprobó las nuevas ayudas para los viajeros después de revisar el presupuesto de este año. Las nuevas tarifas se aplicarán a todos los autobuses a partir del próximo viernes."),
        ("תוכנית התנועה אושרה | כל הפרטים","עיתון הערב","he","מועצת העיר אישרה את תוכנית התנועה החדשה לאחר דיון בתקציב. לפי ההחלטה, התחבורה הציבורית תתחיל לפעול גם בשכונות המרוחקות החל מיום שישי הקרוב."),
    ] {
        let html = page(heading,brand,text);
        let result=parse_with_url(&html,ADDRESS,lang);
        assert_eq!(result.text,text,"{lang}");
        assert_eq!(parse_with_url(&html.replace("visibility:hidden","display:none"),ADDRESS,lang).text,text);
    }
}

#[test]
fn branding_cannot_authorize_another_edition_or_a_withheld_report() {
    let name = "Port closes at 2.15 | What happens next";
    let brand = "Regional Dispatch";
    let html = page(name, brand, REPORT);
    assert_eq!(body(&html), REPORT);
    for changed in [
        html.replacen("<title>Port closes","<title>Airport closes",1),
        html.replace("name\":\"Regional Dispatch", "name\":\"Another publication"),
        html.replace("content=\"Port closes at 2.15","content=\"Port closes at 21.5"),
        html.replace("content=\"article\"","content=\"website\""),
        html.replace("\"@id\":\"https://news.example/ports/announcements/43\"", "\"@id\":\"https://news.example/ports/announcements/42\""),
        html.replace("\"url\":\"https://news.example/ports/announcements/43\"", "\"url\":\"https://other.example/ports/announcements/43\""),
        html.replace("\"articleBody\":","\"isAccessibleForFree\":false,\"articleBody\":"),
        html.replace("\"articleBody\":","\"isMembersOnly\":true,\"articleBody\":"),
        html.replace("\"articleBody\":","\"status\":\"draft\",\"articleBody\":"),
        html.replace("\"articleBody\":","\"isDeleted\":true,\"articleBody\":"),
        html.replace("</head>", "<meta name='og:title' content='Another announcement'></head>"),
        html.replace("</head>","<meta name='access' content='private'></head>"),
        html.replace("</head>","<link rel='canonical' href='/another'></head>"),
        html.replace("</head>", "<script type='application/ld+json'>{\"@type\":\"Article\",\"headline\":\"Earlier story\"}</script></head>"),
        html.replace("</head>","<title>Competing story</title></head>"),
        html.replace("<script","</head><body><script"),
    ] {
        assert_ne!(changed,html);
        assert!(body(&changed).is_empty(),"{changed}");
    }
    assert!(
        parse_with_url(&html, "https://news.example/ports/announcements/44", "en")
            .text
            .is_empty()
    );
}

#[test]
fn a_fragment_in_the_body_or_another_owner_cannot_supply_the_record() {
    let full = "Bridge reopening announced | What drivers need to know";
    let html = page(full, "City Dispatch", REPORT);
    let decoy = r#"<script type="application/ld+json">{"@type":"Thing","name":"articleBody"}</script></head><body><div hidden>"#;
    for variant in [
        html.replacen("<script", &format!("{decoy}<script"), 1),
        html.replace("<body>", "<body data-private='true'>"),
        html.replace("<main ", "<main data-paywall='true' "),
        html.replace("<main ", "<main data-status='draft' "),
        html.replace("<h1>", "<article itemid='/other'><h1>"),
        html.replace("<h1>", "<h1>Correction: "),
        html.replace("</head>", "<meta name='premium' content='true'></head>"),
        html.replace(
            "</head>",
            "<meta name='isAccessibleForFree' content='false'></head>",
        ),
        html.replace(
            "\"articleBody\":",
            "\"@id\":\"https://news.example/ports/announcements/44\",\"articleBody\":",
        ),
        html.replace(
            "\"mainEntityOfPage\":{",
            "\"mainEntityOfPage\":[{\"@id\":\"/other\"}],\"unused\":{",
        ),
    ] {
        assert_ne!(variant, html);
        assert!(body(&variant).is_empty(), "{variant}");
    }
}

#[test]
fn the_identity_evidence_itself_must_be_uncontested() {
    let html = page(
        "Port reopens after inspection | Full report",
        "City Dispatch",
        REPORT,
    );
    for changed in [
        html.replace("<title>", "<title data-status='draft'>"),
        html.replace("<link rel=", "<link hidden rel="),
        html.replace("<meta property=\"og:title\"", "<meta hidden property=\"og:title\""),
        html.replace("<script type=\"application/ld+json\">", "<script type=\"application/ld+json\">[{\"@type\":[\"Article\",\"NewsArticle\"],\"headline\":\"Unrelated report\"},").replace("</script>","]</script>"),
    ] {
        assert_ne!(changed,html);
        assert!(body(&changed).is_empty(),"{changed}");
    }
}

#[test]
fn a_branded_record_must_agree_with_the_publication_controls_and_story_owner() {
    let html = page(
        "Port closes at 2.15 | What happens next",
        "Regional Dispatch",
        REPORT,
    );
    assert_eq!(body(&html), REPORT);
    for changed in [
        html.replace("<script ", "<script data-requires-subscription='true' "),
        html.replace("<link ", "<link data-requires-login='true' "),
        html.replace("<main ", "<main data-article-url='/another' "),
        html.replace("<h1>", "<h1 data-story-url='/another'>"),
    ] {
        assert_ne!(changed, html);
        assert!(body(&changed).is_empty(), "{changed}");
    }
    for declaration in [
        "data-paywall='true'",
        "data-status='draft'",
        "data-article-url='/another'",
    ] {
        let wrapped = html
            .replace("<main ", &format!("<div {declaration}><main "))
            .replace("</main>", "</main></div>");
        assert!(body(&wrapped).is_empty(), "{declaration}");
    }
}

#[test]
fn a_branded_summary_does_not_displace_the_published_component() {
    let full = format!(
        "{REPORT} The union withdrew its objection to the move when the port announced jobs for the crews. \
         The second phase will open by the end of September after a further vote by the board. \
         The new office for permit applications will be at the entrance to the customs building on Riverside Boulevard."
    );
    let component = serde_json::json!({
        "title": "Port closes at 2.15",
        "url": ADDRESS,
        "body": format!("<p>{full}</p>"),
        "sponsored": 0,
        "status": 1
    });
    for summary in [REPORT, "The vote is over."] {
        let html = page(
            "Port closes at 2.15 | What happens next",
            "Regional Dispatch",
            summary,
        )
        .replace(
            "</body>",
            &format!("<article-component :article='{component}'></article-component></body>"),
        );
        assert_eq!(body(&html), full, "{summary}");
    }
}
