use emalpha_newspaper::{archived_body, parse};

#[test]
fn archived_article_with_class_list_instead_of_css_selector() {
    let title = "Board approves a transfer of shares";
    let lead = "The board has agreed to transfer the shares at the end of the quarter.";
    let first =
        "The exchange will cover a total of 123,456 ordinary shares on a one for one basis.";
    let second = "The directors of the new company will be appointed at the next meeting in March.";
    let unrelated = "The central bank published a report about inflation and employment on Monday.";
    let html = format!(
        r#"<html><head><title>{title}</title>
      <script type="application/ld+json">{{"@context":"https://schema.org","@graph":[{{"@type":"NewsArticle","headline":"{title}","isAccessibleForFree":false,
      "hasPart":{{"@type":"WebPageElement","cssSelector":"entry story-copy report"}}}}]}}</script>
      </head><body><main><h1>{title}</h1><p>{lead}</p>
      <div class="report" id="articleLock" style="display: none;">
        <p>{first}</p><div class="related-card"><p>{unrelated}</p></div>
        <h2>Directors</h2><p>{second}</p>
      </div></main></body></html>"#
    );
    assert_eq!(parse(&html, "en").text, lead);
    let text = archived_body(&html, title).expect("explicit archive mode should recover the body");
    assert!(text.contains(first) && text.contains(second), "{text}");
    assert!(!text.contains(unrelated));
}

#[test]
fn standalone_pull_quotes_belong_to_the_declared_section() {
    let page = r#"<script type="application/ld+json">{"@type":"Article","headline":"Informe","isAccessibleForFree":false,"hasPart":{"@type":"WebPageElement","cssSelector":".details"}}</script>
    <div class="details"><p>Primera parte.</p>
    <section class="highlight"><blockquote>“El banco no subirá los tipos”.</blockquote></section>
    <div><h2>“La inversión aumentará”</h2></div>
    <div><h2><a href="/other">“Otra noticia”</a></h2></div>
    <section class="related"><blockquote>“Otro asunto”</blockquote></section>
    <p>Segunda parte.</p></div>"#;
    assert_eq!(archived_body(page,"Informe").unwrap(),"Primera parte.\n\n“El banco no subirá los tipos”.\n\n“La inversión aumentará”\n\nSegunda parte.");
}
