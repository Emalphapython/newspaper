use emalpha_newspaper::parse;

const INTRO: &str = "The investment committee published its review of activity across the markets.";
const END: &str = "The institute expects this trend to continue throughout the coming year.";

fn extract(block: &str) -> String {
    parse(
        &format!(
            "<article><div class='article-body'><p>{INTRO}</p>{block}<p>{END}</p></div></article>"
        ),
        "en",
    )
    .text
}

#[test]
fn chart_and_table_values_follow_their_headings() {
    for (block, value) in [
        ("<figure><strong>The investment committee published estimates of market volatility measured over the past ten years.</strong><div style='display:flex'><span>46,9</span><span>55,9</span></div><figcaption>Source: National Bank monthly statistics.</figcaption></figure>", "46,9"),
        ("<div class='weight-list'><div><span>Speed</span><span>9.5</span></div><div><span>Quality</span><span>8.8</span></div></div><p class='table-caption'>Source: National Bank monthly statistics.</p>", "9.5"),
    ] {
        let body = extract(block);
        assert_eq!(body.matches(value).count(), 1, "{body}");
        assert!(body.find(INTRO).unwrap() < body.find(value).unwrap());
        assert!(body.find(value).unwrap() < body.find(END).unwrap());
        assert!(!extract(&format!("<div inert>{block}</div>")).contains(value));
    }
}

#[test]
fn leading_table_follows_selected_caption() {
    let page = format!("<article><figure><figcaption>Investment volume measured in millions</figcaption><div><table><thead><tr><th>Year</th><th>Volume</th></tr></thead><tbody><tr><td>2026</td><td>56.78</td></tr></tbody></table></div></figure><section><p>{INTRO}</p><p>{END}</p></section></article>");
    let body = parse(&page, "en").text;
    assert_eq!(body.matches("56.78").count(), 1, "{body}");
    assert!(body.find("Investment volume").unwrap() < body.find("56.78").unwrap());
    assert!(body.find("56.78").unwrap() < body.find(INTRO).unwrap());
    assert!(!parse(&page.replace("<figure>", "<figure inert>"), "en")
        .text
        .contains("56.78"));
}

#[test]
fn chart_is_bound_to_the_named_security_and_active_tab() {
    let page = "<article><p>Acme Mining (ACM:TSX) is increasing its production of minerals in the region this year.</p><aside><div>Ownership</div><div>Acme Mining (ACM:TSX)</div><div>Retail 24.5%</div><div role='tablist'>Owners</div><div class='is-on' data-pane='owners'><table><tr><td>Owners</td><td>80000 shares</td></tr></table></div><div data-pane='inactive'>Unrelated inactive pane</div></aside><p>The industry will benefit from the new facility over the coming decade.</p></article>";
    let body = parse(page, "en").text;
    assert!(body.contains("80000 shares"), "{body}");
    assert!(!body.contains("Unrelated inactive pane"));
    for other in [
        page.replacen("ACM:TSX", "XYZ:TSX", 1),
        page.replace("<aside>", "<aside class='premium'>"),
        page.replace("<table>", "<table hidden>"),
    ] {
        assert!(!parse(&other, "en").text.contains("80000 shares"));
    }
}

#[test]
fn repeated_prose_cannot_authorize_sidebar_or_advertising_data() {
    for block in [
        format!("<figure><figcaption>{INTRO}</figcaption><table><tr><th>Year</th></tr><tr><td>456.78</td></tr></table></figure>"),
        format!("<p>{INTRO}</p><div><div>Speed 456.78</div><div>Quality 8.8</div></div><p class='table-caption'>Source: National Bank monthly statistics.</p>"),
    ] {
        let labeled = extract(&format!("<div class='ad'>{block}</div>"));
        assert!(labeled.contains(INTRO) && labeled.contains(END));
        assert_eq!(labeled, extract(&format!("<div>{block}</div>")));
        assert_eq!(labeled.contains("456.78"), block.starts_with("<figure>"));
        for (open,close) in [("aside","aside"), ("div class='ad' data-ad-slot='chart'","div"), ("div data-ad-slot='chart'","div"), ("div class='comments'","div"),
            ("div class='article-sidebar'","div"), ("div role='complementary'","div"),
            ("div class='sponsored-content'","div")] {
            let body = extract(&format!("<{open}>{block}</{close}>"));
            assert!(body.contains(INTRO) && body.contains(END), "{body}");
            assert!(!body.contains("456.78"), "{open} leaked into {body}");
        }
    }
}

#[test]
fn page_layout_sidebar_does_not_hide_main_figures() {
    let figure = "<figure><figcaption>Investment volume measured in millions</figcaption><div><table><thead><tr><th>Year</th><th>Volume</th></tr></thead><tbody><tr><td>2026</td><td>56.78</td></tr></tbody></table></div></figure>";
    for (open, close) in [
        ("<body class='has-sidebar'>", "</body>"),
        ("<div class='st-sidebar__main' role='main'>", "</div>"),
        ("<body class='no-sidebar'>", "</body>"),
    ] {
        let page = format!(
            "{open}<article>{figure}<section><p>{INTRO}</p><p>{END}</p></section></article>{close}"
        );
        assert_eq!(
            parse(&page, "en").text.matches("56.78").count(),
            1,
            "{open}"
        );
    }
}

#[test]
fn figure_itself_can_be_an_ad_or_sidebar() {
    for marker in [
        "class='sponsored'",
        "class='sponsored-content'",
        "role='complementary'",
        "class='article-sidebar'",
    ] {
        let block = format!("<figure {marker}><figcaption>{INTRO}</figcaption><table><tr><th>Year</th></tr><tr><td>456.78</td></tr></table></figure>");
        for tag in ["figure", "table", "tr", "td"] {
            let marked = block
                .replace(&format!("<figure {marker}>"), "<figure>")
                .replace(&format!("<{tag}>"), &format!("<{tag} {marker}>"));
            let body = extract(&marked);
            assert!(body.contains(INTRO) && body.contains(END));
            assert!(
                !body.contains("456.78"),
                "{tag} {marker} leaked into {body}"
            );
        }
    }
}
