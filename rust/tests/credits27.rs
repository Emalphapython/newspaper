use emalpha_newspaper::parse;
const FIRST: &str =
    "The city council voted to approve the final budget on Tuesday after several months of debate.";
const LAST:&str="Members of the council will return to the city next week to discuss their plans for the coming year.";

#[test]
fn labeled_sources_stay_with_selected_reporting() {
    for (markup,credit) in [
 ("<p>(<em>With inputs from PTI</em>)</p>", "(With inputs from PTI)"),
 ("<p><em>Fonte: <a href='https://example.com/news'>Agência de Notícias do Paraná (AEN-PR)</a></em></p>", "Fonte: Agência de Notícias do Paraná (AEN-PR)"),
 ("<p>&nbsp;</p><p><sup>Fuente: Sin Permiso - Noviembre 2026</sup></p>", "Fuente: Sin Permiso - Noviembre 2026"),
 ("<div><p><img src='x'></p></div><p>SOURCE TCL CSOT</p>", "SOURCE TCL CSOT"),
 ("<div class='ad-slot'></div><div class='source'><strong>Πηγή:</strong> ΑΠΕ - ΜΠΕ</div>", "Πηγή: ΑΠΕ - ΜΠΕ"),
 ] {
  let html=format!("<article><p>{FIRST}</p><p>{LAST}</p>{markup}</article>");
  assert_eq!(parse(&html,"en").text,format!("{FIRST}\n\n{LAST}\n\n{credit}"),"{markup}");
  let labeled=html.replace(markup,&format!("<div class='ad'>{markup}</div>"));
  let visible=parse(&labeled,"en").text;
  assert!(visible.contains(FIRST) && visible.contains(LAST));
  for flag in ["hidden", "class='ad' data-ad-slot='source'", "data-access='premium'"]{
   let hidden=html.replace(markup,&format!("<div {flag}>{markup}</div>"));
   assert!(!parse(&hidden,"en").text.contains(credit),"{hidden}");
  }
 }
}

#[test]
fn signed_paragraph_blocks() {
    let html=format!("<article><div><p>{FIRST}</p></div><div><p>{LAST}</p></div><div><p><b><i>Australian Associated Press</i></b></p></div></article>");
    assert_eq!(
        parse(&html, "en").text,
        format!("{FIRST}\n\n{LAST}\n\nAustralian Associated Press")
    );
    let story=format!("<article><a class='author' href='/author'>ABC</a><div class=\"paragraph\">{FIRST}</div><div class=\"paragraph\">{LAST}</div><div class=\"paragraph\"><b>ABC</b></div></article>");
    assert!(parse(&story, "en").text.ends_with("\n\nABC"));
}
