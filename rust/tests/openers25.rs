use emalpha_newspaper::parse;
const BODY:&str="The authorities have published the full details of the case in a new report on the future of the city and the surrounding region.";
const LEAD:&str="The first figures show how the communities in the area are expected to benefit from the investment.";
#[test]
fn selected_openings() {
    for (before, after) in [
        (
            "<article><h1>Local news</h1><p class='leading-relaxed'>",
            "</p><div class='article-body'>",
        ),
        (
            "<article><h1>Local news</h1><p class='linha-fina'>",
            "</p><div class='in-artigo__corpo'>",
        ),
        (
            "<article><div class='single-excerpt'>",
            "</div><div class='single-content'>",
        ),
        (
            "<article><div itemprop='articleBody'><table></table><p>",
            "</p></div><div class='ql-editor'>",
        ),
    ] {
        let html = format!("{before}{LEAD}{after}<p>{BODY}</p></div></article>");
        assert_eq!(
            parse(&html, "en").text,
            format!("{LEAD}\n\n{BODY}"),
            "{before}"
        );
        let hidden = html.replace(LEAD, &format!("<span hidden>{LEAD}</span>"));
        assert!(!parse(&hidden, "en").text.contains(LEAD));
        if before.contains("articleBody") {
            let ad = html.replace(LEAD, &format!("<span class='sponsored'>{LEAD}</span>"));
            assert_eq!(parse(&ad, "en").text, BODY);
        }
    }
}
#[test]
fn bullets() {
    let html=format!("<article><div class='article-body'><div>{BODY}</div><div>The government published results for all of the following indicators:</div><div>* Growth.</div><div>* Public spending on local investment and transport.</div><div>* Education.</div><div><br></div><div>{LEAD}</div></div></article>");
    assert!(parse(&html, "en").text.contains(
        "* Growth.\n\n* Public spending on local investment and transport.\n\n* Education."
    ));
}

#[test]
fn unrelated_or_unpublished_openings() {
    for intro in [
        format!("<div hidden id='S:1'><div class='single-excerpt'>{LEAD}</div><div class='single-content'><p>{BODY}</p></div></div>"),
        format!("<aside><div class='single-excerpt'>{LEAD}</div><div class='single-content'><p>Other story</p></div></aside>")
    ]{
        let html=format!("{intro}<article><p>{BODY}</p></article>");
        assert_eq!(parse(&html,"en").text,BODY);
    }
}

#[test]
fn editor_wrappers_require_selected_neighbors() {
    let detail="The authorities also identified the manager of the company in their investigation of the last transaction.";
    let gap = format!(
        "{}<p>{detail}</p>{}",
        "<div>\n".repeat(12),
        "</div>\n".repeat(12)
    );
    let html = format!(
        "<article><div class='tdb-block-inner'><p>{BODY}</p>{gap}<p>{LEAD}</p></div></article>"
    );
    assert_eq!(
        parse(&html, "en").text,
        format!("{BODY}\n\n{detail}\n\n{LEAD}")
    );
    for bad in ["hidden", "class='sponsored'"] {
        let other = html.replace(&format!("<p>{detail}"), &format!("<p {bad}>{detail}"));
        assert!(!parse(&other, "en").text.contains(detail));
    }
}
