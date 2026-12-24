use emalpha_newspaper::parse;
#[test]
fn open_comparison_in_story_keeps_column_labels_and_facts() {
    let start =
        "The council published a comparison of employment in the two towns over the last year.";
    let end =
        "The report will be presented to the members of the council during the meeting on Friday.";
    let panel="<details open><summary>Public employment</summary><div><div><div>North</div><p>The city added 104 new jobs in the public sector last year.</p></div><div><div>South</div><p>The city eliminated 500 jobs in the public sector last year.</p><p hidden>Secret draft</p></div></div></details>";
    let html = format!(
        "<article><div><p>{start}</p><section>{panel}</section><p>{end}</p></div></article>"
    );
    let text = parse(&html, "en").text;
    assert_eq!(text,format!("{start}\n\nPublic employment\n\nNorth\n\nThe city added 104 new jobs in the public sector last year.\n\nSouth\n\nThe city eliminated 500 jobs in the public sector last year.\n\n{end}"));
    assert_eq!(
        parse(&html.replace("details open", "details hidden"), "en").text,
        format!("{start}\n\n{end}")
    );
}
