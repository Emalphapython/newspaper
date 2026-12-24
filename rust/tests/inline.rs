use emalpha_newspaper::parse;

const FOLLOWUP: &str = "There are many positions on the council and they are up for a vote today.";

fn article(fragment: &str) -> String {
    let html = format!("<article><div>{fragment}<p>{FOLLOWUP}</p></div></article>");
    parse(&html, "en").text
}

#[test]
fn inline_spacing_follows_the_element_boundary() {
    let expected = "Read about the vote , then read the report from the city.";
    for fragment in [
        "<p>Read about the <code>vote</code>, then read the report from the city.</p>",
        "<div>Read about the <a href='/vote'>vote</a>, then read the report from the city.</div>",
    ] {
        assert_eq!(article(fragment), format!("{expected}\n\n{FOLLOWUP}"));
    }
}

#[test]
fn transparent_inline_elements_preserve_authored_spacing() {
    let fragment = "<p>The <b>co</b>operation <span>with</span> local residents was a <a href='/vote'>success</a>, and the city celebrated.</p>";
    let expected = "The cooperation with local residents was a success, and the city celebrated.";
    assert_eq!(article(fragment), format!("{expected}\n\n{FOLLOWUP}"));
}

#[test]
fn breaks_preserve_blank_lines_inside_and_at_the_end_of_paragraphs() {
    let fragment =
        "<p>Read the report from the city.<br><br>Read the report from the council.<br></p>";
    let expected = "Read the report from the city.\n\n\n\nRead the report from the council.";
    assert_eq!(article(fragment), format!("{expected}\n\n\n\n{FOLLOWUP}"));
}

#[test]
fn ordered_list_and_quote_keep_all_text_in_one_paragraph() {
    let start = "The records of the city and council are now available to the public.";
    let expected = format!(
        "{start}\n\nRead the report from the city. Read the report from the council.\n\n{FOLLOWUP}"
    );
    for fragment in [
        "<ol><li>Read the report from the city.</li><li>Read the report from the council.</li></ol>",
        "<blockquote><p>Read the report from the city.</p><p>Read the report from the council.</p></blockquote>",
    ] {
        assert_eq!(article(&format!("<p>{start}</p>{fragment}")), expected);
    }
}

#[test]
fn unordered_list_keeps_item_boundaries() {
    let start = "The records of the city and council are now available to the public.";
    let fragment = "<ul><li>Read the report from the city.</li><li>Read the report from the council.</li></ul>";
    assert_eq!(
        article(&format!("<p>{start}</p>{fragment}")),
        format!("{start}\n\nRead the report from the city.\n\nRead the report from the council.\n\n{FOLLOWUP}")
    );
}
