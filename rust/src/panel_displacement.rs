use super::{
    access_marker, hidden, named, normalize, open_graph, unrelated_detail, ElementRef, HashSet,
    Html,
};

// Only displace a result consisting entirely of list items in one non-story panel.
fn owns(panel: ElementRef, selected: &str) -> bool {
    let mut items = panel
        .descendent_elements()
        .filter(|e| e.value().name() == "li")
        .map(|e| normalize(&e.text().collect::<String>()));
    selected.split("\n\n").all(|line| items.any(|v| v == line))
}

fn unsafe_node(e: ElementRef) -> bool {
    access_marker(e) || unrelated_detail(e) || hidden(e, true, &HashSet::new(), false, false)
}

fn public(e: ElementRef) -> bool {
    !std::iter::once(e)
        .chain(e.ancestors().filter_map(ElementRef::wrap))
        .any(unsafe_node)
}

fn preview(panel: ElementRef, description: &str) -> Option<String> {
    let wrapper = panel.prev_siblings().find_map(ElementRef::wrap)?;
    let mut children = wrapper.children().filter_map(ElementRef::wrap);
    let gate = children.next_back()?;
    if gate.attr("id") != Some("paywall") || gate.children().next().is_some() {
        return None;
    }
    let block = if named(wrapper, "article_body") || named(wrapper, "article-body") {
        children.next_back()?
    } else {
        wrapper
    };
    if !block
        .value()
        .classes()
        .any(|c| c == "free" || c.ends_with("-free") || c.ends_with("_free"))
        || !block
            .ancestors()
            .filter_map(ElementRef::wrap)
            .any(|e| e.value().name() == "article")
        || !public(block)
    {
        return None;
    }
    let mut paras = Vec::new();
    for p in block.child_elements().take_while(|p| *p != gate) {
        if p.value().name() != "p"
            || p.descendants().filter_map(ElementRef::wrap).any(|v| {
                unsafe_node(v)
                    || !matches!(v.value().name(), "p" | "span" | "strong" | "em" | "b" | "i")
            })
        {
            return None;
        }
        let line = normalize(&p.text().collect::<String>());
        if !line.is_empty() {
            paras.push(line)
        }
    }
    (paras.len() >= 2 && paras[0] == description).then(|| paras.join("\n\n"))
}

pub(super) fn recover(doc: &Html, selected: &str) -> Option<String> {
    let root = doc.root_element();
    let description = normalize(open_graph(root, "og:description")?.split('<').next()?);
    if description.chars().count() < 8 {
        return None;
    }
    let mut panels = root.descendent_elements().filter(|e| {
        named(*e, "contact") || named(*e, "subscription_plan") || named(*e, "subscription-plan")
    });
    let panel = panels.next()?;
    if panels.next().is_some() || !owns(panel, selected) {
        return None;
    }
    if !named(panel, "contact") {
        return preview(panel, &description);
    }
    // Require an entire short disclosure matching metadata, optionally after a byline.
    if !selected.contains('@') || !selected.to_ascii_lowercase().contains("copyright") {
        return None;
    }
    let mut bodies = root
        .descendent_elements()
        .filter(|e| e.attr("itemprop") == Some("articleBody"));
    let e = bodies.next()?;
    if bodies.next().is_some() || !public(e) {
        return None;
    }
    let text = normalize(
        e.children()
            .find_map(|n| n.value().as_text().filter(|t| !t.trim().is_empty()))?,
    );
    let prefix = text.strip_suffix(&description)?.trim();
    (prefix.is_empty()
        || (prefix.starts_with('[') && prefix.ends_with(']') && prefix.chars().count() < 48))
        .then_some(text)
}
#[cfg(test)]
mod tests {
    use super::recover;
    use scraper::Html;

    fn run(page: &str, lines: &str) -> Option<String> {
        recover(&Html::parse_document(page), lines)
    }

    #[test]
    fn only_public_paragraphs_before_empty_gate() {
        let plan = "Free trial\n\nFirst month\n\nMore news\n\nFull paper";
        let lead = "The hospital held a seminar on a newly developed treatment this week.";
        let page = format!(
            r#"<meta property="og:description" content="Medical seminar"><article>
        <div class="article_body"><div class="system-free"><p>Medical seminar</p><p>{lead}</p><div id="paywall"></div></div>
        <div class="subscription_plan"><ul><li>Free trial</li><li>First month</li><li>More news</li><li>Full paper</li></ul></div></div></article>"#
        );
        assert_eq!(run(&page, plan), Some(format!("Medical seminar\n\n{lead}")));
        for attr in [
            "hidden",
            "inert",
            "data-paid='true'",
            "class='ad'",
            "class='premium'",
        ] {
            assert_eq!(
                run(&page.replace("<p>", &format!("<p {attr}>")), plan),
                None
            );
        }
        assert_eq!(
            run(
                &page.replace("id=\"paywall\">", "id=\"paywall\">Private"),
                plan
            ),
            None
        );
        assert_eq!(run(&page, "Different news"), None);
    }

    #[test]
    fn contact_panel_loses_to_verified_body_text() {
        let lines = "desk@example.test\n\nRegistered 2021\n\nEditor Kim\n\nCopyright";
        let lead =
            "The bank raised its dividend to 300 won per share. The payout totals 13 billion won.";
        let page = format!(
            r#"<meta property="og:description" content="{lead}&lt;iframe">
        <div itemprop="articleBody">[Wire] {lead}<br><div>Advertisement</div></div>
        <div class="contact"><ul><li>desk@example.test</li><li>Registered 2021</li><li>Editor Kim</li><li>Copyright</li></ul></div>"#
        );
        assert_eq!(run(&page, lines), Some(format!("[Wire] {lead}")));
        assert_eq!(
            run(
                &page.replace("<div itemprop", "<div hidden itemprop"),
                lines
            ),
            None
        );
        assert_eq!(
            run(&page.replace("[Wire] ", "[Wire] Unverified "), lines),
            None
        );
        assert_eq!(run(&page.replace("contact", "editorial"), lines), None);
    }
}
