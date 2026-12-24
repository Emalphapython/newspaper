use emalpha_newspaper::parse;
#[test]
fn collapsed_comparison_requires_the_same_ordered_products() {
    let panel="<li><button>Safety</button><div inert aria-hidden='true' style='height:0px;overflow:hidden'><table><tr><td>Airbags</td><td>6 Airbags</td><td>8 Airbags</td></tr><tr><td>Safety rating</td><td></td><td>5 Stars</td></tr><tr hidden><td>Secret</td><td>100</td><td>300</td></tr></table></div></li>";
    let page=format!("<h1>Model One vs Model Two</h1><table><thead><tr><th>Features</th><th>Model One</th><th>Model Two</th></tr></thead></table><ul>{panel}</ul>");
    let v = parse(&page, "en").text;
    assert!(
        v.contains("Airbags | 6 Airbags | 8 Airbags")
            && v.contains("Safety rating |  | 5 Stars")
            && !v.contains("Secret"),
        "{v}"
    );
    for invalid in [
        page.replace("Model One vs Model Two", "Model Two vs Model One"),
        page.replace("<ul>", "<ul hidden>"),
        format!("<script>{{\"isAccessibleForFree\": false}}</script>{page}"),
    ] {
        assert!(!parse(&invalid, "en").text.contains("6 Airbags"));
    }
}

#[test]
fn a_long_comparison_overview_can_still_need_the_feature_rows() {
    let intro = "The two models are available in several versions with different prices and performance figures. ".repeat(5);
    let panel="<li><button>Safety</button><div inert aria-hidden='true' style='height:0px;overflow:hidden'><table><tr><td>Airbags</td><td></td><td>6 Airbags</td></tr><tr><td>Driver assistance</td><td></td><td>Level 2</td></tr></table></div></li>";
    let page=format!("<h1>Model One vs Model Two</h1><p>{intro}</p><table><thead><tr><th>Features</th><th>Model One</th><th>Model Two</th></tr></thead><tbody><tr><td>Prices</td><td>45000</td><td>46000</td></tr></tbody></table><ul>{panel}</ul>");
    let text = parse(&page, "en").text;
    assert!(
        text.contains("several versions")
            && text.contains("Airbags |  | 6 Airbags")
            && text.contains("Driver assistance |  | Level 2"),
        "{text}"
    );
    assert!(!parse(
        &page.replace("Model One vs Model Two", "Model Two vs Model One"),
        "en"
    )
    .text
    .contains("6 Airbags"));
}
