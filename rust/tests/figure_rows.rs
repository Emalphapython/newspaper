use emalpha_newspaper::parse;
fn story(detail: &str, sections: bool) -> String {
    let p="The council has released the figures for the first half of the year and the data shows an increase in the cost of housing.";
    let intro = format!("<p>{p}</p>").repeat(2);
    let end = format!("<p>{p}</p>").repeat(7);
    let html = if sections {
        format!("<div><section>{intro}</section>{detail}<section>{end}</section></div>")
    } else {
        format!("<div>{intro}{detail}{end}</div>")
    };
    parse(&html, "en").text
}
#[test]
fn short_gallery_label_requires_matching_alt() {
    let text=story("<ul><li><div><a href='a'><img alt='River villa'></a><p><span class='gallery-caption'>River villa</span></p></div></li><li><div><a href='b'><img alt='Beach'></a><p><span class='gallery-caption'>Other story</span></p></div></li></ul>",false);
    assert!(text.contains("River villa") && !text.contains("Other story"));
}
#[test]
fn nested_section_before_main_section() {
    let text=story("<section><section><p>The price of a new apartment in the district was up by ten percent over the year.</p><p>Older apartments also rose in value over the same period.</p><p><a href='/elsewhere'>Other story describing the recent sales of several apartments.</a></p></section></section>",true);
    assert!(text.contains("new apartment") && !text.contains("Other story"));
}
#[test]
fn rating_and_summary_inside_review() {
    let text=story("<div data-star='0' data-vote='0'><h2><a href='/buy'>Basic plan</a></h2><div><div><div data-percentage='78'><div><strong>78%</strong></div></div></div><div class='ratings-summary'><div><p>The package includes unlimited calls to most of the countries on the list.</p></div></div><div data-percentage='80'><div>95%</div></div></div></div>",false);
    assert!(text.contains("78%") && text.contains("unlimited calls") && !text.contains("95%"));
}
