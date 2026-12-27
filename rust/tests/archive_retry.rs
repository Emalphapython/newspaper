use emalpha_newspaper::parse_with_url;
const URL: &str = "https://paper.example/daily?page=3";
const HEAD: &str = "District closes five schools after flood";
const REPORT: &str = "Five local schools will close until Friday following flooding. Students will continue lessons online while crews repair the classrooms.";
const OTHER: &str = "The orchestra announced another free concert on Saturday evening in the park.";
fn fixture(head: &str, report: &str, other: &str) -> String {
    let mut items = String::new();
    let mut updates = Vec::new();
    for (i, name) in ["Music", "Sports", "Weather"].iter().enumerate() {
        let id = format!("item-{i}");
        let text = if i == 0 {
            format!("{other} ").repeat(6)
        } else {
            format!("The {name} bulletin appears again next week after the holiday.")
        };
        items.push_str(&format!(r#"<li><article><h3 id="{id}"><time datetime="2026-12-16">16</time> {name}</h3><p>{text}</p></article></li>"#));
        updates.push(serde_json::json!({"@id": format!("{URL}#post-{id}"),"mainEntityOfPage":{"@id": URL},"datePublished":"2026-12-16T00:00:00Z","headline":name}));
    }
    let ld = serde_json::json!({"@graph":[{"@type":"LiveBlogPosting","url":URL,"isAccessibleForFree":true,"coverageEndTime":"2026-12-18T00:00:00Z","liveBlogUpdate":updates}]});
    format!(
        r#"<title>{head}, 3/4</title>
<meta property="og:type" content="website"><meta property="og:title" content="{head}, 3/4">
<meta property="og:description" content="{report}"><meta property="og:url" content="{URL}">
<link rel="canonical" href="{URL}"><script type="application/ld+json">{ld}</script>
<main><h1>{head}</h1><p>{report}</p><ol>{items}</ol></main>"#
    )
}

#[test]
fn paginated_daily_feed_keeps_its_visible_report() {
    for (lang,title,lead,other) in [
        ("en",HEAD,REPORT,OTHER),
        ("es","Cierre de cinco escuelas tras inundación","Cinco escuelas permanecerán cerradas hasta el viernes tras la inundación. Los alumnos continuarán las clases en línea durante las reparaciones.","Una orquesta actuará en el parque de la ciudad el próximo sábado por la tarde."),
        ("ur","سیلاب کے بعد پانچ اسکول بند کر دیے گئے","شدید سیلاب کے باعث پانچ اسکول جمعہ تک بند رہیں گے۔ ضلعی انتظامیہ کا کہنا ہے کہ مرمت کے دوران طلبہ گھر سے ہی آن لائن کلاسوں میں شرکت کریں گے۔","شہر کے مرکزی پارک میں ہفتے کی شام موسیقی کا ایک پروگرام منعقد کیا جائے گا۔")
    ] {
        let article=parse_with_url(&fixture(title,lead,other),URL,lang);
        assert_eq!(article.text,lead,"{lang}");
        assert!(article.title.starts_with(title));
    }
}

#[test]
fn a_feed_lead_cannot_override_a_post_link_or_conflicting_evidence() {
    let html = fixture(HEAD, REPORT, OTHER);
    for url in [
        format!("{URL}#item-0"),
        format!("{URL}#post-item-0"),
        format!("{URL}&post=item-0#item-0"),
        URL.replace("page=3", "post=item-0#item-0"),
        URL.replace("page=3", "page=4"),
        URL.replace("paper.", "other."),
    ] {
        assert_ne!(parse_with_url(&html, &url, "en").text, REPORT, "{url}");
    }
    for page in [
        html.replace("</h1><p>", "</h1><p hidden>"),
        html.replace("</h1><p>", "</h1><p data-private='true'>"),
        html.replace(&format!("<p>{REPORT}</p>"), ""),
        html.replace(
            "rel=\"canonical\" href=\"https://paper.",
            "rel=\"canonical\" href=\"https://other.",
        ),
        html.replace("og:description", "unrelated"),
        html.replace("LiveBlogPosting", "WebPage"),
        html.replace("2026-12-18", "2026-12-16"),
        html.replace("#post-item-2", "#post-item-1"),
        html.replace("isAccessibleForFree\":true", "isAccessibleForFree\":false"),
    ] {
        assert_ne!(parse_with_url(&page, URL, "en").text, REPORT);
    }
}

#[test]
fn retry_binary_and_editor_notice_but_keep_readable_news() {
    let junk = "ab�\u{12}m��1\u{3}�".repeat(110);
    let notice = "You have permission to edit this article.";
    for unusable in [
        &junk[..],
        notice,
        "Too Many Requests\n\nclient_ip: 192.0.2.1\nrequest_id: 123456",
    ] {
        let doc = format!("<article><p>{unusable}</p></article>");
        assert!(parse_with_url(&doc, URL, "en").text.is_empty());
    }
    for ok in [
        format!("� {REPORT}"),
        format!("{notice} {REPORT}"),
        format!("{} {REPORT}", "�".repeat(65)),
    ] {
        let doc = format!("<article><p>{ok}</p></article>");
        assert!(parse_with_url(&doc, URL, "en").text.contains(REPORT));
    }
}
