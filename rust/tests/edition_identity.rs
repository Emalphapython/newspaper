use emalpha_newspaper::parse_with_url;

const URL: &str = "https://local.example/budget/current";
const TITLE: &str = "Council expands heating assistance";
const LEAD: &str = "The council increased the heating allowance to $650 for each eligible family.";
const OLD: &str = "The council increased the heating allowance to $300 for each eligible family.";
const SHARED: &str =
    "The program was established to help residents of the mountain districts through the winter.";
const LIMIT: &str = "The new budget covers 128 households and excludes residents who already receive a housing grant.";
const RULING: &str = "The high court later suspended the entire program while it considers a challenge to the city funding rules.";

fn page(current_first: bool) -> String {
    let current =
        format!("<article><h1>{TITLE}</h1><p>{LEAD}</p><p>{SHARED}</p><p>{LIMIT}</p></article>");
    let other = format!(
        "<article><h2>Previous budget</h2><time datetime='2024-10-20'>October 20</time>\
         <h3><a href='/budget/previous'>{TITLE}</a></h3><p>{OLD}</p><p>{SHARED}</p>\
         <p>The old budget covers 54 households and allows residents to receive a housing grant.</p>\
         <p>{RULING}</p></article>"
    );
    let articles = if current_first {
        current + &other
    } else {
        other + &current
    };
    format!("<title>{TITLE}</title><link rel='canonical' href='{URL}'><main>{articles}</main>")
}

#[test]
fn separately_linked_editions_can_share_background() {
    for first in [false, true] {
        let article = parse_with_url(&page(first), URL, "en");
        assert_eq!(article.title, TITLE);
        assert_eq!(article.text, format!("{LEAD}\n\n{SHARED}\n\n{LIMIT}"));
    }
}

#[test]
fn an_ambiguous_link_or_a_repeated_opening_protects_the_longer_report() {
    let html = page(false);
    for changed in [
        html.replace("/budget/previous", "/budget/current?view=all"),
        html.replace("/budget/previous", "/budget/current/2"),
        html.replace("/budget/previous", "https://outside.example/report"),
        html.replace("<a href", "<a rel='next' href"),
        html.replace("<a href", "<a download href"),
        html.replace("<h3>", "<h3 hidden>"),
        html.replace("<h3>", "<div>").replace("</h3>", "</div>"),
        html.replace("<main>", "<base href='https://outside.example/'><main>"),
        html.replace("<main>", "<link rel='next' href='/budget/previous'><main>"),
        html.replace(OLD, LEAD),
        html.replacen(SHARED, &format!("{SHARED} Funding is on hold."), 1),
        format!("<meta property='og:description' content='{OLD}'>{html}"),
    ] {
        let text = parse_with_url(&changed, URL, "en").text;
        assert!(text.contains(RULING), "{changed}");
    }
}

fn weak_column(title: &str, label: &str, lead: &str, context: &str, lang: &str) -> String {
    let html = format!(
        "<title>{title}</title><main><article><h1>{title}</h1>\
        <div class='{label}'><p>{lead}</p><p>{context}</p></div></article></main>"
    );
    parse_with_url(&html, URL, lang).text
}

#[test]
fn matching_the_subject_is_insufficient_when_the_decision_changes() {
    for (lang, title, matching, opposite, context) in [
        (
            "ja",
            "市議会が新しい鉄道路線の建設を承認",
            "市議会が新しい鉄道路線の建設を承認し、来年春に着工する方針を決めました。",
            "市議会が新しい鉄道路線の建設を否決し、計画の見直しを求めることを決めました。",
            "この路線は市の西部にある住宅地と中心部を結ぶ計画で、住民の関心を集めていました。",
        ),
        (
            "zh",
            "市议会批准新铁路建设计划",
            "市议会批准新铁路建设计划，决定在明年春季正式开始建设。",
            "市议会否决新铁路建设计划，并要求交通部门重新评估有关项目。",
            "这条铁路连接城市西部的住宅区和市中心，受到当地居民的广泛关注。",
        ),
    ] {
        for label in ["share", "related"] {
            let story = weak_column(title, label, matching, context, lang);
            assert!(
                story.contains(matching) && story.contains(context),
                "{story}"
            );
            let disputed = weak_column(title, label, opposite, context, lang);
            assert!(disputed.is_empty(), "{label} {lang} {disputed}");
        }
    }
}

#[test]
fn the_first_matching_figure_cannot_confirm_a_different_final_rate() {
    let title = "Savings bank raises deposit rate from 3% to 5%";
    let matching =
        "The savings bank raises deposit rate from 3% to 5% after an emergency vote last night.";
    let different =
        "The savings bank raises deposit rate from 3% to 4% after a scheduled meeting last month.";
    let context="The new rate applies only to customers who keep their accounts open for more than two years.";
    for label in ["share", "related"] {
        let story = weak_column(title, label, matching, context, "en");
        assert!(
            story.contains(matching) && story.contains(context),
            "{story}"
        );
        let disputed = weak_column(title, label, different, context, "en");
        assert!(disputed.is_empty(), "{label} {disputed}");
    }
}

#[test]
fn an_article_declaration_can_support_a_reworded_short_dispatch() {
    let heading = "海湾轮渡暂时停航";
    let dispatch = "海湾轮渡因大风停航两天，周五恢复运营。";
    let html = format!(
        "<title>{heading}</title><meta property='og:title' content='{heading}'>\
        <meta property='og:type' content='article'><article><h1>{heading}</h1>\
        <div class='share'><p>{dispatch}</p></div></article>"
    );
    assert_eq!(parse_with_url(&html, URL, "zh").text, dispatch);
    let different = html.replace(
        "content='海湾轮渡暂时停航'",
        "content='沙漠铁路调整列车时刻'",
    );
    assert!(parse_with_url(&different, URL, "zh").text.is_empty());
}

#[test]
fn preserve_decimal_rates_when_the_year_moves_but_reject_a_different_edition() {
    let heading = "2027年公共住房租金下调1.5%";
    let context = "新收费办法不会影响民营租赁住房，市住房局将在下月公布详细的实施方案。";
    let moved = "公共住房租金下调１．５％的决定已获通过，新的收费标准将从2027年初开始执行。";
    let text = weak_column(heading, "share", moved, context, "zh");
    assert!(text.contains(moved) && text.contains(context), "{text}");
    for different in [
        "2026年公共住房租金下调1.5%的决定已获通过，新的收费标准将在六月公布。",
        "2027年公共住房租金下调15%的决定已获通过，新的收费标准将在六月公布。",
    ] {
        let text = weak_column(heading, "share", different, context, "zh");
        assert!(text.is_empty(), "{text}");
    }
}

#[test]
fn a_leading_decimal_or_a_detached_sign_changes_a_rate() {
    let title = "Savings bank sets deposit rate at 5%";
    let context = "The decision applies only to accounts that remain open for more than two years.";
    for rate in [".5%", "．５％", "− 5%", "-5%", "0.5%", ".5 %"] {
        let lead = format!(
            "The savings bank sets deposit rate at {rate} after an emergency vote last night."
        );
        let text = weak_column(title, "related", &lead, context, "en");
        assert!(text.is_empty(), "{rate} {text}");
    }
    let lead = "The savings bank sets deposit rate at ５％ after an emergency vote last night.";
    assert!(weak_column(title, "related", lead, context, "en").contains(lead));
}

#[test]
fn the_same_percentage_does_not_establish_the_day_of_the_report() {
    let title = "Market update for 29 April — Stocks gain 5%";
    let other =
        "Market update for 28 April — Stocks gain 5% after a strong session on the main exchange.";
    let context =
        "The exchange said the trading volume had also increased across all major sectors.";
    let text = weak_column(title, "related", other, context, "en");
    assert!(text.is_empty(), "{text}");
    let current = "Stocks gain 5% in the market update for 29 April after a strong session on the main exchange.";
    assert!(weak_column(title, "related", current, context, "en").contains(current));
}

#[test]
fn a_report_can_add_comparisons_between_or_after_the_headline_figures() {
    let context="The figures cover the entire region and include the latest revisions by the national statistics office.";
    let end="The next figures will be released at the end of the quarter following a review of all regional returns.";
    for (title, lead, different) in [
        ("Regional output rose 5.3% in the third quarter",
         "Regional output rose 5.3% in the third quarter, up from 3% in the previous period.",
         "Regional output rose 3% in the third quarter, down from 5.3% in the previous period."),
        ("City council commits $15.6 million for water treatment in 2027",
         "The city council commits $15.6 million for water treatment over the closing months of 2026 and the start of 2027.",
         "The city council commits $14.2 million for water treatment over the closing months of 2026 and the start of 2027."),
    ] {
        let body = format!("{context}</p><p>{end}");
        let story = weak_column(title,"related",lead,&body,"en");
        assert!(story.contains(lead)&&story.contains(end),"{story}");
        let disputed = weak_column(title,"related",different,&body,"en");
        assert!(disputed.is_empty(),"{disputed}");
    }
}
