use emalpha_newspaper::parse;
const A: &str = "The town plans to open the new library to the public by the end of the month.";
const B: &str =
    "The library will have a cafe and a large room for meetings at the back of the building.";
#[test]
fn linked_story_context() {
    let link = format!("{A} {B}");
    let intro = "In the 2013 examination, the technical candidates took";
    let body=format!("<article><p>{A}</p><p itemprop=description><a href='/news'>{link}</a></p><p><a href='/'>More.</a></p><p>{intro} <a href='/exam'>the following required subjects for their chosen specialty</a>:</p><ul><li>Math</li></ul><p>{B}</p></article>");
    assert_eq!(parse(&body,"en").text,format!("{A}\n\n{link}\n\n{intro} the following required subjects for their chosen specialty:\n\nMath\n\n{B}"));
}
#[test]
fn linked_opening() {
    let body = format!(
        "<div itemprop=articleBody><p>{A} <a href='/source'>{B} {A}</a></p><p>{B}</p></div>"
    );
    assert_eq!(parse(&body, "en").text, format!("{A} {B} {A}\n\n{B}"));
}
#[test]
fn editor_lines_and_graph() {
    let body=format!("<article><div>{A}<div><br></div><div>North Station</div><div><br></div><div>South Station</div><div><br></div><div style='display:inline-block; width:30%'>2013</div><div style='display:inline-block; width:50%'>53%</div><p>{B}</p></div></article>");
    assert_eq!(
        parse(&body, "en").text,
        format!("{A}\n\nNorth Station\n\nSouth Station\n\n2013\n\n53%\n\n{B}")
    );
}
#[test]
fn split_sections() {
    let part = |text: &str| {
        format!("<div class=field__item><div class='paragraph paragraph--type--free-text'><div class=text-formatted><p>{text}</p></div></div></div>")
    };
    let body=format!("<article><div class=field__items>{}<article><p>Other reading.</p></article>{}</div></article>",part(A),part(B));
    assert_eq!(parse(&body, "en").text, format!("{A}\n\n{B}"));
}
