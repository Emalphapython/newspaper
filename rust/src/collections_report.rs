//! Recover collections only when the selected copy identifies their owner.
use super::{
    access_marker, hidden_control, id_or_class, named, normalize, HashMap, HashSet, NodeId,
    Passage, RESTRICTED,
};
use scraper::{ElementRef, Html};

fn blocked(n: ElementRef) -> bool {
    hidden_control(n)
        || access_marker(n)
        || id_or_class(n).any(|v| RESTRICTED.is_match(v))
        || matches!(
            n.value().name(),
            "aside" | "nav" | "footer" | "template" | "script" | "style" | "form" | "dialog" | "a"
        )
}
fn prose(n: ElementRef) -> Option<String> {
    if n.ancestors().filter_map(ElementRef::wrap).any(blocked)
        || n.descendants().filter_map(ElementRef::wrap).any(blocked)
    {
        return None;
    }
    Some(normalize(&n.text().collect::<String>()))
}
pub(super) fn guide(doc: &Html, title: &str, current: &str) -> Option<String> {
    let mut grids = doc
        .root_element()
        .descendants()
        .filter_map(ElementRef::wrap)
        .filter(|n| {
            named(*n, "grid")
                && n.parent()
                    .and_then(ElementRef::wrap)
                    .is_some_and(|m| m.value().name() == "main")
        });
    let grid = grids.next()?;
    let intro = prose(
        grid.prev_siblings()
            .filter_map(ElementRef::wrap)
            .find(|n| n.value().name() == "p" && named(*n, "intro"))?,
    )?;
    let count = grid.child_elements().count();
    if grids.next().is_some()
        || !(3..=100).contains(&count)
        || ![title, &intro]
            .iter()
            .all(|t| t.split_whitespace().any(|s| s.parse() == Ok(count)))
    {
        return None;
    }
    let mut lines = vec![intro];
    let mut matched = false;
    for card in grid.child_elements() {
        if card.value().name() != "article" || !named(card, "card") {
            return None;
        }
        let heading = card.child_elements().next()?;
        if heading.value().name() != "h3" {
            return None;
        }
        lines.push(prose(heading)?);
        for child in card.child_elements().skip(1) {
            if child
                .value()
                .classes()
                .any(|c| matches!(c, "ad" | "advertisement" | "related" | "promo"))
            {
                continue;
            }
            if named(child, "meta") {
                lines.push(prose(child)?);
            } else if child.value().name() == "p" {
                let t = prose(child)?;
                matched |= t.chars().nth(45).is_some() && current.contains(&t);
                lines.push(t);
            }
        }
    }
    matched.then(|| lines.join("\n\n"))
}
pub(super) fn release(doc: &Html, title: &str, current: &str) -> Option<String> {
    let nodes = || {
        doc.root_element()
            .descendants()
            .filter_map(ElementRef::wrap)
    };
    let desc = nodes()
        .find(|n| n.value().name() == "meta" && n.attr("name") == Some("description"))?
        .attr("content")?;
    if desc.chars().nth(59).is_none()
        || !nodes().any(|n| {
            named(n, "modal-body")
                && n.child_elements().any(|p| {
                    p.value().name() == "p"
                        && prose(p).is_some_and(|s| !s.is_empty() && current.ends_with(&s))
                })
        })
    {
        return None;
    }
    let panel = nodes().find(|n| named(*n, "metadata__container"))?;
    let fields = || panel.descendants().filter_map(ElementRef::wrap);
    (fields().any(|n| named(n, "value") && prose(n).as_deref() == Some(title))
        && fields().any(|n| n.value().name() == "p" && prose(n).as_deref() == Some(desc)))
    .then(|| desc.to_owned())
}

// A block editor can put a list or table in a sibling of two prose
// widgets. Require both surrounding lines to be consecutive in the winner.
pub(super) fn restore_blocks(doc: &Html, current: &mut String) {
    for grid in doc
        .root_element()
        .descendants()
        .filter_map(ElementRef::wrap)
        .filter(|e| {
            named(*e, "elementor-widget-container")
                && e.parent()
                    .and_then(ElementRef::wrap)
                    .is_some_and(|p| named(p, "elementor-widget-theme-post-content"))
        })
    {
        let children = grid.child_elements().collect::<Vec<_>>();
        for group in children.windows(3) {
            let [before, block, after] = group else {
                continue;
            };
            if block.attr("class").is_some()
                || !block
                    .descendants()
                    .filter_map(ElementRef::wrap)
                    .any(|n| matches!(n.value().name(), "ul" | "table"))
            {
                continue;
            }
            let (Some(a), Some(b)) = (prose(*before), prose(*after)) else {
                continue;
            };
            if a.is_empty() || b.is_empty() {
                continue;
            }
            let pair = format!("{a}\n\n{b}");
            if current.matches(&pair).count() != 1 || prose(*block).is_none() {
                continue;
            }
            let parts = block
                .descendants()
                .filter_map(ElementRef::wrap)
                .filter(|n| matches!(n.value().name(), "li" | "tr"))
                .map(|n| {
                    if n.value().name() == "li" {
                        normalize(&n.text().collect::<String>())
                    } else {
                        n.child_elements()
                            .map(|c| normalize(&c.text().collect::<String>()))
                            .collect::<Vec<_>>()
                            .join(" | ")
                    }
                })
                .collect::<Vec<_>>();
            if parts.len() >= 2 && parts.iter().all(|x| !x.is_empty() && !current.contains(x)) {
                *current =
                    current.replacen(&pair, &format!("{a}\n\n{}\n\n{b}", parts.join("\n\n")), 1)
            }
        }
    }
}

// A winning row already contains the report, including short corrections.
// Drop only explicit adverts and a directly linked secondary story.
fn selected_row(row: ElementRef, passages: &mut Vec<Passage>, url: &str) -> Option<()> {
    let page = url::Url::parse(url).ok()?;
    // A linked source can precede a correction. Require a separate
    // destination and a new heading inside the following editor.
    let secondary = |widget: ElementRef| {
        let heading = widget.prev_siblings().find_map(ElementRef::wrap)?;
        let first = widget.child_elements().next()?.child_elements().next()?;
        if heading.attr("data-widget_type") != Some("heading.default")
            || !matches!(first.value().name(), "h2" | "h3")
        {
            return None;
        }
        let link = heading
            .descendent_elements()
            .find(|a| a.value().name() == "a")?;
        let target = page.join(link.attr("href")?).ok()?;
        let other = target.origin() != page.origin()
            || target.path().trim_end_matches('/') != page.path().trim_end_matches('/');
        let label = super::title_key(&normalize(&link.text().collect::<String>()));
        (other
            && !label.is_empty()
            && link.text().eq(heading.text())
            && widget.descendent_elements().any(|n| {
                matches!(n.value().name(), "p" | "h2" | "h3")
                    && super::title_key(&normalize(&n.text().collect::<String>())).contains(&label)
            }))
        .then_some(heading.id())
    };
    let mut omit = HashSet::new();
    let mut editors = 0;
    for widget in row.child_elements() {
        match widget.attr("data-widget_type")? {
            "advertisement.default" => (),
            "heading.default" => continue,
            "text-editor.default" => {
                let Some(heading) = secondary(widget) else {
                    editors += 1;
                    continue;
                };
                omit.insert(heading);
            }
            _ => return None,
        }
        omit.insert(widget.id());
    }
    if editors < 2 || omit.is_empty() {
        return None;
    }
    passages.retain(|p| !p.groups.iter().any(|g| omit.contains(g)));
    Some(())
}

pub(super) fn disputed_widget(n: ElementRef, url: &str) -> bool {
    static MASK: super::LazyLock<super::Regex> = super::LazyLock::new(|| {
        super::Regex::new(r"(?i)clip|filter|overflow|vertical-align|position|transparent|font-size\s*:\s*0(?:[a-z%!;\s]|$)").unwrap()
    });
    super::owner_layout::disputed_report(n, url)
        || n.attr("data-post-url").is_some_and(|v| v != url)
        || n.attr("data-href").is_some()
        || n.attr("data-url").is_some_and(|v| v != url)
        || n.attr("data-password-protected").is_some()
        || n.attr("itemprop") == Some("relatedLink")
        || matches!(n.attr("role"), Some("feed" | "comment" | "tabpanel"))
        || n.attr("style").is_some_and(|s| MASK.is_match(s))
}

// A generated ID like "share-dilution" may trip a sharing filter. Require
// the ID to spell the plain heading, directly above a scored paragraph.
fn section_label(n: ElementRef, text: &str) -> Option<NodeId> {
    let slug = |s: &str| super::title_key(s).replace(' ', "");
    let id = n.attr("id")?;
    let next = super::next_element(n)?;
    (super::layout_recovery::layout_label(n, id)
        && slug(id) == slug(text)
        && n.value().attrs().count() == 1
        && n.descendent_elements()
            .skip(1)
            .all(|c| c.value().attrs().next().is_none())
        && next.value().name() == "p")
        .then_some(next.id())
}

// Account for every line, including table labels. The noise filter may
// have removed an inline minus sign or a qualification from a passage.
fn widget_lines(
    widget: ElementRef,
    visible: &HashMap<NodeId, &Passage>,
    labels: &mut HashMap<NodeId, String>,
    url: &str,
) -> Option<(Vec<NodeId>, bool)> {
    use super::story_focus;
    const LINKS: &[&str] = &[
        "related",
        "related news",
        "related stories",
        "read also",
        "read more",
        "related articles",
        "see also",
    ];
    let grid = widget.child_elements().next()?;
    if !named(grid, "elementor-widget-container") || widget.child_elements().nth(1).is_some() {
        return None;
    }
    let mut ids = Vec::new();
    let mut prose = false;
    for n in widget.descendent_elements() {
        let tag = n.value().name();
        let direct = n.parent() == Some(*grid);
        if tag == "style" && direct {
            continue;
        }
        if disputed_widget(n, url)
            || story_focus::foreign_report(n, url)
            || story_focus::ambiguous_inline(n)
            || n.attr("data-elementor-type").is_some()
        {
            return None;
        }
        match tag {
            "p" | "h2" | "h3" | "li" => (),
            "div" if n != widget && n != grid => return None,
            "div" | "table" | "tbody" | "tr" | "td" | "th" | "ul" | "ol" => {
                if n.children()
                    .any(|c| c.value().as_text().is_some_and(|s| !s.trim().is_empty()))
                {
                    return None;
                }
                continue;
            }
            "span" | "strong" | "em" | "b" | "i" | "a"
                if n.ancestors()
                    .take(8)
                    .take_while(|a| a.id() != grid.id())
                    .filter_map(ElementRef::wrap)
                    .any(|a| matches!(a.value().name(), "p" | "li" | "h2" | "h3")) =>
            {
                continue
            }
            _ => return None,
        }
        let text = normalize(&n.text().collect::<String>());
        if text.is_empty() {
            continue;
        }
        let heading = matches!(tag, "h2" | "h3");
        if story_focus::joined_digits(n)
            || heading && LINKS.contains(&super::title_key(&text).as_str())
        {
            return None;
        }
        if direct && heading && !visible.contains_key(&n.id()) {
            let next = section_label(n, &text)?;
            visible.get(&next).filter(|p| p.score > 0)?;
            labels.insert(next, format!("{text}\n\n"));
            continue;
        }
        let p = visible.get(&n.id())?;
        if p.text != text
            || !p.unlinked
                && (tag != "p"
                    || n.descendent_elements().any(|a| {
                        a.value().name() == "a" && normalize(&a.text().collect::<String>()) == text
                    }))
        {
            return None;
        }
        prose |=
            tag == "p" && direct && p.score > 0 && p.sentence && text.chars().nth(59).is_some();
        ids.push(n.id());
    }
    (!ids.is_empty()).then_some((ids, prose))
}

// A single post can alternate headings and prose across multiple columns.
// Stop at another story or panel, even if a later editor looks identical.
pub(super) fn post_widgets(
    passages: &mut Vec<Passage>,
    winner: ElementRef,
    page: &super::layout_recovery::Page<'_>,
    title: &str,
) -> Option<HashSet<NodeId>> {
    use super::{embedded, owner_layout, story_focus, Edge};
    let row = named(winner, "e-con-inner");
    if !row && !named(winner, "elementor-widget-container") {
        return None;
    }
    let post = winner
        .ancestors()
        .filter_map(ElementRef::wrap)
        .find(|n| n.attr("data-elementor-type").is_some())?;
    let root = page.doc.root_element();
    let url = embedded::permalink(page.url, super::open_graph(root, "og:url"));
    let article = post
        .ancestors()
        .filter_map(ElementRef::wrap)
        .find(|n| n.value().name() == "article")?;
    let foreign = |n| story_focus::foreign_report(n, url);
    let previous = post.prev_siblings().find_map(ElementRef::wrap);
    if post.attr("data-elementor-type") != Some("wp-post")
        || post.attr("data-elementor-post-type") != Some("post")
        || post.attr("data-elementor-id")?.parse::<u64>().is_err()
        || std::iter::once(post)
            .chain(post.ancestors().filter_map(ElementRef::wrap))
            .any(|n| disputed_widget(n, url) || n != article && foreign(n))
        || previous.is_some_and(|prev| {
            prev.descendent_elements()
                .any(|n| owner_layout::linked_heading(n) || foreign(n))
        })
        || !page.agrees("og:url", true, |s| s == url)
        || !page.agrees("og:type", true, |s| s == "article")
        || !page.permits_recovery()
        || !matches!(
            embedded::matching_report(page.doc, title, url),
            embedded::ArticleRecord::Missing | embedded::ArticleRecord::Single(None)
        )
    {
        return None;
    }
    if row {
        selected_row(winner, passages, url)?;
        return Some(HashSet::new());
    }
    let visible = passages
        .iter()
        .filter(|p| p.article == Some(article.id()) && p.body.is_none())
        .map(|p| (p.id, p))
        .collect();
    let mut selected = HashSet::new();
    let mut labels = HashMap::new();
    let mut pending = None;
    let mut matched = false;
    let mut count = 0;
    let row_layout = |n| named(n, "e-con-inner") || named(n, "elementor-widget-wrap");
    let mut region = vec![post];
    let mut walk = post.traverse().skip(1);
    while let Some(edge) = walk.next() {
        let Edge::Open(node) = edge else { continue };
        if node.value().as_text().is_some_and(|s| !s.trim().is_empty()) {
            return None;
        }
        let Some(n) = ElementRef::wrap(node) else {
            continue;
        };
        let kind = n.attr("data-widget_type");
        if kind.is_some() || n.value().name() == "style" {
            walk.find(|edge| matches!(edge, Edge::Close(c) if c.id() == n.id()))?;
            if n.value().name() == "style"
                || matches!(
                    kind,
                    Some("advertisement.default" | "table-of-contents.default")
                )
                || n.text().all(|s| s.trim().is_empty())
            {
                continue;
            }
        }
        if disputed_widget(n, url)
            || foreign(n)
            || n.attr("data-elementor-type").is_some()
            || n.attr("aria-label").is_some()
            || named(n, "recommended")
        {
            break;
        }
        // Only editors, their headings and their containers can contribute.
        // A collapsed table of contents is independent of the article.
        if region.len() >= 2048 {
            return None;
        }
        let Some(kind) = kind else {
            region.push(n);
            if !matches!(n.value().name(), "div" | "section") {
                return None;
            }
            if n.value().attrs().next().is_some()
                && !row_layout(n)
                && !named(n, "elementor-element")
                && !named(n, "elementor-container")
            {
                break;
            }
            continue;
        };
        let parent = n.parent().and_then(ElementRef::wrap)?;
        let heading = kind == "heading.default";
        if !row_layout(parent)
            || !heading
                && (kind != "text-editor.default" || !named(n, "elementor-widget-text-editor"))
            || heading
                && n.descendent_elements().any(|c| {
                    matches!(c.value().name(), "h1" | "h4" | "h5" | "h6")
                        || owner_layout::linked_heading(c)
                })
        {
            break;
        }
        region.extend(n.descendent_elements().take(2049 - region.len()));
        let (ids, prose) = widget_lines(n, &visible, &mut labels, url)?;
        if heading {
            if ids.len() != 1 || pending.replace(ids[0]).is_some() {
                return None;
            }
            continue;
        }
        selected.extend(pending.take());
        if prose {
            count += 1;
            matched |= n.child_elements().next() == Some(winner);
        } else {
            // Only a short, unlinked qualification can stand without paragraph-length prose.
            let [id] = ids.as_slice() else { return None };
            let line = visible.get(id)?;
            if !line.unlinked || line.text.chars().nth(59).is_some() {
                return None;
            }
        }
        selected.extend(ids);
    }
    if !matched || count < 2 {
        return None;
    }
    if region.len() > 2048 || owner_layout::styled_edit(root, &region) {
        return None;
    }
    for p in passages.iter_mut() {
        if let Some(heading) = labels.get(&p.id) {
            p.text.insert_str(0, heading);
        }
    }
    // The winner is fixed. Preserve short qualifications at either end.
    let mut run = passages.iter_mut().filter(|p| selected.contains(&p.id));
    for edge in [run.next(), run.next_back()].into_iter().flatten() {
        edge.score = edge.score.max(1);
    }
    Some(selected)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn list_requires_two_consecutive_anchors_and_public_items() {
        let page = "<div class='elementor-widget-theme-post-content'><div class='elementor-widget-container'><div><h2>Forecast</h2></div><div><ul dir='ltr'><li>Tokyo grew 1%</li><li>London fell 3%</li></ul></div><div><h2>Markets</h2></div></div></div>";
        let restore = |html: &str, text: &str| {
            let mut body = text.to_owned();
            restore_blocks(&Html::parse_document(html), &mut body);
            body
        };
        let current = "Forecast\n\nMarkets";
        assert_eq!(
            restore(page, current),
            "Forecast\n\nTokyo grew 1%\n\nLondon fell 3%\n\nMarkets"
        );
        assert_eq!(
            restore(&page.replace("<li>", "<li hidden>"), current),
            current
        );
        assert_eq!(restore(page, "Markets"), "Markets");
    }
}
