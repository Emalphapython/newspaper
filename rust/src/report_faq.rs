//! A trailing FAQ can carry substantive qualifications and comparisons.
//! JSON-LD verifies the complete sequence. Only the public DOM supplies text.
use super::{
    collections_report::disputed_widget, embedded, layout_recovery, normalize, owner_layout,
    story_focus, Article, Edge, HashSet,
};
use scraper::{ElementRef, Html};
use serde_json::{json, Value};

fn text(e: ElementRef) -> String {
    normalize(&e.text().collect::<String>())
}

fn only<T>(mut nodes: impl Iterator<Item = T>) -> Option<T> {
    let node = nodes.next()?;
    nodes.next().is_none().then_some(node)
}

// A single matching story and question list must identify this page.
fn declarations(root: ElementRef, url: &str, title: &str) -> Option<Value> {
    let (mut faq, mut story) = (None, None);
    let scripts = root
        .descendent_elements()
        .filter(|e| embedded::structured_script(*e));
    for script in scripts {
        let raw = script.text().next().filter(|s| s.len() <= 256 * 1024)?;
        let data: Value = serde_json::from_str(raw).ok()?;
        let slot = match data["@type"].as_str()? {
            "FAQPage" => &mut faq,
            "Article" | "NewsArticle" | "BlogPosting" => &mut story,
            _ => continue,
        };
        let mut context = script.ancestors().filter_map(ElementRef::wrap);
        let page = &data["mainEntityOfPage"];
        let other = ["url", "canonicalUrl", "@id"]
            .iter()
            .filter_map(|k| data.get(*k))
            .chain(page.get("url"))
            .chain(page.get("@id"))
            .any(|v| v.as_str().is_none_or(|s| s.split('#').next() != Some(url)));
        if other
            || data.get("mainEntityOfPage").is_some_and(|p| !p.is_object())
            || context.any(|e| disputed_widget(e, url))
            || slot.replace(data).is_some()
        {
            return None;
        }
    }
    let story = story?;
    let faq = faq?;
    let plain = faq
        .as_object()?
        .keys()
        .all(|k| matches!(k.as_str(), "@context" | "@type" | "mainEntity" | "url"));
    (plain && story["headline"] == title && story["mainEntityOfPage"]["@id"] == url).then_some(faq)
}

// No link, update or qualification may separate the selected ending from
// the list. The only intervening text we can disregard is its plain label.
fn follows(ending: &str, start: ElementRef, story: ElementRef, title: &str, url: &str) -> bool {
    let mut heading = false;
    let after = story.traverse().skip_while(|edge| match edge {
        Edge::Close(n) => {
            ElementRef::wrap(*n).is_none_or(|p| p.value().name() != "p" || text(p) != ending)
        }
        _ => true,
    });
    for edge in after {
        let Edge::Open(n) = edge else { continue };
        if n.id() == start.id() {
            return true;
        }
        if let Some(el) = ElementRef::wrap(n) {
            if !matches!(el.value().name(), "div" | "section" | "h2" | "h3" | "h4")
                || !public(el, story, url)
            {
                return false;
            }
        } else if let Some(t) = n.value().as_text().filter(|s| !s.trim().is_empty()) {
            let Some(parent) = n.parent().and_then(ElementRef::wrap) else {
                return false;
            };
            let name = normalize(t).to_lowercase();
            if heading
                || !matches!(parent.value().name(), "h2" | "h3" | "h4")
                || !(matches!(name.as_str(), "faq" | "faqs" | "frequently asked questions")
                    || name.strip_prefix("questions about ").is_some_and(|topic| {
                        topic.contains(' ') && title.to_lowercase().contains(topic)
                    }))
            {
                return false;
            }
            heading = true;
        }
    }
    false
}

static SEPARATE: super::LazyLock<super::Regex> = super::LazyLock::new(|| {
    super::Regex::new(r"(?i)(?:^|[-_\s])(?:archived?|old|withdrawn|superseded|expired|retracted|correction|editor[-_]note|teaser|recommended|disabled)(?:$|[-_\s])").unwrap()
});

// A correction may follow any wrapper of the final answer. A visible
// disclaimer heading can separate a final non-reporting section.
fn ends_report<'a>(
    start: ElementRef<'a>,
    story: ElementRef,
    region: &mut Vec<ElementRef<'a>>,
) -> bool {
    let mut disclaimer = false;
    let tail = start
        .ancestors()
        .take_while(|n| n.id() != story.id())
        .flat_map(|n| n.next_siblings())
        .flat_map(|n| n.descendants());
    for n in tail {
        if let Some(e) = ElementRef::wrap(n) {
            if disclaimer {
                if super::heading_tag(e.value().name())
                    || super::id_or_class(e).any(|s| SEPARATE.is_match(s))
                {
                    return false;
                }
                continue;
            }
            region.push(e);
            match e.value().name() {
                "div" | "section" => {}
                "h2" | "h3" | "h4"
                    if e.child_elements().next().is_none()
                        && text(e).eq_ignore_ascii_case("Disclaimer") =>
                {
                    disclaimer = true
                }
                _ => return false,
            }
        } else if !disclaimer && n.value().as_text().is_some_and(|s| !s.trim().is_empty()) {
            return false;
        }
    }
    true
}

fn label(e: ElementRef) -> bool {
    matches!(e.value().name(), "summary" | "h3")
        || e.value().name() == "div"
            && e.child_elements()
                .next()
                .is_some_and(|n| matches!(n.value().name(), "button" | "a"))
}

// Accept plain headings, open details or a unique two-way link between
// an enabled control and its adjacent panel.
fn question(row: ElementRef, panel: ElementRef, duplicates: &HashSet<&str>) -> Option<String> {
    let head = row.child_elements().next()?;
    if story_focus::joined_digits(head) {
        return None;
    }
    let Some(control) = head.child_elements().next() else {
        let open = head.value().name() == "summary" && row.value().name() == "details";
        return (head.value().name() == "h3" || open).then(|| text(head));
    };
    let id = panel.attr("id")?;
    let target = panel.attr("aria-labelledby")?;
    let toggle = control.attr("data-target");
    let anchor = format!("#{id}");
    let valid = match control.value().name() {
        "button" => control.attr("href").is_none(),
        "a" => {
            let link = control.attr("href")?;
            link == anchor || toggle.is_some() && link.eq_ignore_ascii_case(&anchor)
        }
        _ => false,
    };
    let name = text(control);
    (valid
        && toggle.is_none_or(|v| v == anchor)
        && [id, target]
            .iter()
            .all(|s| !s.trim().is_empty() && !duplicates.contains(s))
        && control.attr("aria-controls") == Some(id)
        && [control.attr("id"), head.attr("id")].contains(&Some(target))
        && matches!(control.attr("aria-expanded"), Some("true" | "false"))
        && control.attr("disabled").is_none()
        && control.attr("aria-disabled").is_none_or(|v| v == "false")
        && text(head) == name)
        .then_some(name)
}

// A flattened answer cannot verify gaps, spans or visual signs. Restrict
// these tables to rectangular text rows and plain typographic emphasis.
fn plain_table(table: ElementRef) -> bool {
    let mut width = None;
    table.descendent_elements().all(|e| {
        if e.value().attrs().any(|(k, v)| {
            k != "style"
                || !v.trim().starts_with("font-weight:")
                || v.trim_end_matches(';').contains(';')
        }) {
            return false;
        }
        match e.value().name() {
            "table" => e == table,
            "thead" | "tbody" | "tfoot" | "p" | "b" | "strong" | "em" | "span" => true,
            "tr" => {
                let cells = e.child_elements().count();
                cells >= 2 && width.replace(cells).is_none_or(|n| n == cells)
            }
            "td" | "th" => e.text().any(|t| !t.trim().is_empty()),
            _ => false,
        }
    })
}

// Require each paragraph or cell to be a single uninterrupted text run.
// Wrapping emphasis is harmless. Joining split digits or signs is not.
fn answer(panel: ElementRef) -> Option<String> {
    let mut copy = String::new();
    let mut previous = None;
    for n in panel.descendants() {
        if let Some(e) = ElementRef::wrap(n) {
            let plain = match e.value().name() {
                "div" | "table" | "thead" | "tbody" | "tfoot" | "tr" | "td" | "th" => true,
                "p" | "span" | "b" | "strong" | "em" => e.text().any(|s| !s.trim().is_empty()),
                "i" => {
                    copy.is_empty()
                        && e.attr("aria-hidden") == Some("true")
                        && text(e.parent().and_then(ElementRef::wrap)?)
                            .eq_ignore_ascii_case("Edit content")
                }
                _ => false,
            };
            if !plain || e.attr("title").is_some() {
                return None;
            }
        }
        let Some(run) = n.value().as_text().filter(|s| !s.trim().is_empty()) else {
            continue;
        };
        let mut parents = n.ancestors().filter_map(ElementRef::wrap);
        let block =
            parents.find(|e| !matches!(e.value().name(), "span" | "b" | "strong" | "em"))?;
        // A separate editing control may precede the published paragraphs.
        let mut children = block.child_elements();
        if copy.is_empty()
            && run.trim().eq_ignore_ascii_case("Edit content")
            && children
                .next()
                .is_some_and(|e| e.attr("aria-hidden") == Some("true"))
        {
            continue;
        }
        only(block.text().filter(|s| !s.trim().is_empty()))?;
        let row = parents
            .take_while(|e| *e != panel)
            .find(|e| e.value().name() == "tr");
        if !copy.is_empty() {
            let same_row = row.is_some() && row == previous;
            copy.push_str(if same_row { " " } else { "\n\n" });
        }
        copy.push_str(&normalize(run));
        previous = row;
    }
    Some(copy)
}

fn public(n: ElementRef, story: ElementRef, url: &str) -> bool {
    if story_focus::ambiguous_inline(n)
        || (n != story && story_focus::foreign_report(n, url))
        || n.attr("aria-label").is_some()
        || n.attr("aria-disabled").is_some_and(|v| v != "false")
        || n.attr("data-publication-status")
            .is_some_and(|v| !v.eq_ignore_ascii_case("published"))
        || super::id_or_class(n).any(|s| super::NOISE.is_match(s) || SEPARATE.is_match(s))
    {
        return false;
    }
    match n.value().name() {
        // The ordinary widget check excludes these tags. Accept only a
        // plain disclosure and the native attributes used to bind a panel.
        "details" => n.attr("open").is_some() && n.value().attrs().count() == 1,
        "button" => {
            !owner_layout::disputed_slot(n, url)
                && n.value()
                    .attrs()
                    .all(|(k, _)| matches!(k, "id" | "type" | "aria-controls" | "aria-expanded"))
        }
        "table" => plain_table(n),
        "i" if n.first_child().is_none() => {
            n.attr("aria-hidden") == Some("true")
                && n.value()
                    .attrs()
                    .all(|(k, _)| matches!(k, "aria-hidden" | "class"))
        }
        _ => !disputed_widget(n, url),
    }
}

pub(super) fn supplement(doc: &Html, url: &str, article: &Article) -> Option<String> {
    // A sign or negation rendered solely by CSS is absent from both the
    // DOM and a flattened answer. Decline pages with generated labels.
    static GENERATED: super::LazyLock<super::Regex> = super::LazyLock::new(|| {
        super::Regex::new(r#"(?i):(?:before|after)\b[^{]*\{[^{}]*\bcontent\s*:\s*(?:['"][^'"]|(?:attr|var|url)\()"#).unwrap()
    });
    let root = doc.root_element();
    let page = layout_recovery::Page::new(doc, url);
    let nodes = || root.descendent_elements();
    let heading = only(nodes().filter(|n| n.value().name() == "h1"))?;
    let story = only(nodes().filter(|n| n.value().name() == "article"))?;
    if article.title.is_empty()
        || article.title.len() > 1024
        || text(heading) != article.title
        || !page.agrees("og:url", true, |s| s == url)
        || embedded::conflicting_url(root, url)
        || !page.agrees("og:type", true, |s| s == "article")
        || !page.agrees("og:title", true, |s| s == article.title)
        || !page.agrees("premium", false, |v| matches!(v, "false" | "0"))
        || !page.permits_recovery()
    {
        return None;
    }
    let faq = declarations(root, url, &article.title)?;
    let items = faq["mainEntity"].as_array()?;
    let first = items.first()?["name"].as_str()?;
    let labels = story
        .descendent_elements()
        .filter(|e| label(*e) && text(*e) == first);
    let start = only(labels)?.parent().and_then(ElementRef::wrap)?;
    let ending = article.text.lines().last()?;
    let mut region = start
        .ancestors()
        .chain(heading.ancestors())
        .chain(heading.descendants())
        .filter_map(ElementRef::wrap)
        .collect::<Vec<_>>();
    if !(2..=24).contains(&items.len())
        || ending.chars().nth(24).is_none()
        || !follows(ending, start, story, &article.title, url)
        || !ends_report(start, story, &mut region)
        || start
            .next_siblings()
            .any(|n| n.value().as_text().is_some_and(|t| !t.trim().is_empty()))
    {
        return None;
    }
    let mut seen = HashSet::new();
    let ids = nodes().filter_map(|e| e.attr("id"));
    let duplicates = ids.filter(|s| !seen.insert(*s)).collect();
    let mut rows = std::iter::once(start).chain(start.next_siblings().filter_map(ElementRef::wrap));
    let mut lines = Vec::new();
    let mut answers = String::new();
    let body = normalize(&article.text);
    for item in items {
        let row = rows.next()?;
        let mut children = row.children();
        let panel = only(row.child_elements().skip(1))?;
        if panel.value().name() != "div"
            || children.any(|c| c.value().as_text().is_some_and(|s| !s.trim().is_empty()))
        {
            return None;
        }
        let title = question(row, panel, &duplicates)?;
        let copy = answer(panel)?;
        // Require exact plain Question and Answer records. An extra URL,
        // access flag or alternate version makes the pair ambiguous.
        let pair = json!({"@type":"Question", "name":title,
            "acceptedAnswer":{"@type":"Answer", "text":normalize(&copy)}});
        if item != &pair
            || [&title, &copy]
                .into_iter()
                .any(|s| s.is_empty() || lines.contains(s))
            || body.contains(&title)
            || copy.split("\n\n").any(|s| body.contains(s))
        {
            return None;
        }
        region.extend(row.descendants().filter_map(ElementRef::wrap));
        answers.push_str(&copy);
        answers.push(' ');
        lines.push(title);
        lines.push(copy);
    }
    if rows.next().is_some()
        || region.len() > 1024
        || region.iter().any(|n| !public(*n, story, url))
        || !layout_recovery::on_topic(&article.title.to_lowercase(), &answers.to_lowercase(), true)
        || owner_layout::styled_edit(root, &region)
        || nodes().any(|e| e.value().name() == "style" && e.text().any(|s| GENERATED.is_match(s)))
    {
        return None;
    }
    Some(lines.join("\n\n"))
}
