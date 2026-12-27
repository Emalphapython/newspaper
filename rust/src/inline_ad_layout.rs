//! Layout names can describe controls placed alongside the main report.
use super::{named, open_graph, NOISE};
use scraper::ElementRef;

pub(super) fn editorial(e: ElementRef, token: &str) -> bool {
    if e.value().name() == "div" {
        return article_grid(e, token) || story_column(e, token) || sharing_columns(e, token);
    }
    if e.value().name() == "section" {
        if let Some((base, region)) = token.split_once("--ads-") {
            return !base.is_empty()
                && named(e, base)
                && !NOISE.is_match(base)
                && (2..=4).contains(&region.len())
                && region.bytes().all(|b| b.is_ascii_alphabetic())
                && main_article(e, base).is_some();
        }
    }
    if !matches!(
        token,
        "article_inline_ad_target"
            | "article-inline-ad-target"
            | "story_inline_ad_target"
            | "story-inline-ad-target"
    ) || e.value().name() != "section"
        || !e
            .ancestors()
            .take(3)
            .filter_map(ElementRef::wrap)
            .any(|a| a.value().name() == "article")
    {
        return false;
    }
    let Some(root) = e.ancestors().filter_map(ElementRef::wrap).last() else {
        return false;
    };
    let Some(summary) = open_graph(root, "og:description") else {
        return false;
    };
    if summary.chars().nth(39).is_none() {
        return false;
    }
    // Require a matching introductory paragraph and separate reporting.
    let Some(lead) = e
        .descendants()
        .take(12)
        .filter_map(ElementRef::wrap)
        .find(|p| p.value().name() == "p")
    else {
        return false;
    };
    lead.text().any(|s| s.trim() == summary.trim())
        && e.child_elements().take(32).any(|p| {
            p.value().name() == "p"
                && p.id() != lead.id()
                && p.text().flat_map(str::chars).nth(39).is_some()
        })
}

// A sharing rail and the actual article can be siblings in either order.
// Exempt only their joint layout label. The rail, the body and any other
// class on the layout still pass through the regular visibility checks.
fn sharing_columns(layout: ElementRef, token: &str) -> bool {
    let tool = |v: &str| matches!(v, "social" | "share");
    let words = token.split(['-', '_']);
    if !words.clone().any(tool)
        || !words
            .clone()
            .any(|v| matches!(v, "article" | "story" | "post" | "body"))
        || words.filter(|v| !tool(v)).any(|v| NOISE.is_match(v))
    {
        return false;
    }
    let mut columns = layout.child_elements();
    let (Some(a), Some(b), None) = (columns.next(), columns.next(), columns.next()) else {
        return false;
    };
    let body = |n: ElementRef| {
        super::article_body(n)
            || n.value()
                .classes()
                .any(|v| v.split(['-', '_']).any(|word| word == "body"))
    };
    let (report, rail) = match (body(a), body(b)) {
        (true, false) => (a, b),
        (false, true) => (b, a),
        _ => return false,
    };
    let label = |e: ElementRef| {
        std::iter::once(e.value().name())
            .chain(super::id_or_class(e))
            .flat_map(str::split_ascii_whitespace)
            .any(|s| s.split(['-', '_']).any(tool))
    };
    // A labelled widget may contain its own instructions. An unlabelled
    // column with prose and a nested share button could be a second story.
    let widget = label(rail);
    let mut labelled = widget;
    for (i, n) in rail.descendent_elements().enumerate() {
        if i >= 128
            || matches!(n.value().name(), "article" | "blockquote")
            || (!widget && n.value().name() == "p")
        {
            return false;
        }
        labelled |= label(n);
    }
    if !labelled
        || report
            .descendent_elements()
            .take(128)
            .filter(|n| n.value().name() == "p")
            .nth(1)
            .is_none()
    {
        return false;
    }
    for n in [report, layout]
        .into_iter()
        .chain(layout.ancestors().take(8).filter_map(ElementRef::wrap))
    {
        if super::owner_layout::article_conflict(n, "") {
            return false;
        }
        if n.value().name() == "article" {
            return n
                .descendent_elements()
                .take(128)
                .take_while(|e| *e != layout)
                .any(|h| h.value().name() == "h1" && !super::hidden_control(h))
                && super::article_access(layout, None) != Some(false);
        }
    }
    false
}

// A regional ad setting can apply to the page layout. Confirm the same
// component owns the main column, visible headline and article. Leave
// its individual slots and every other class to the usual filters.
fn main_article(section: ElementRef, base: &str) -> Option<()> {
    let wrapper = section
        .child_elements()
        .find(|n| n.value().name() == "div")?;
    let main = wrapper
        .child_elements()
        .find(|n| n.value().name() == "main")?;
    let mut children = main.child_elements();
    let header = children.find(|n| n.value().name() == "header")?;
    let title = header.child_elements().find(|n| n.value().name() == "h1")?;
    let article = children.find(|n| n.value().name() == "article")?;
    if !named(main, &format!("{base}__main"))
        || !named(article, &format!("{base}__content"))
        || !title.text().any(|t| !t.trim().is_empty())
        || [section, wrapper, main, header, title, article]
            .into_iter()
            .any(|n| super::owner_layout::uncertain_source(n, ""))
    {
        return None;
    }
    article
        .child_elements()
        .filter(|e| e.value().name() == "p")
        .nth(1)?;
    Some(())
}

// Both the grid and its center column carry an ad placement name.
// Ignore only these two tokens. Side slots and nested ads are still filtered.
fn article_grid(e: ElementRef, token: &str) -> bool {
    let (grid, prefix) = if let Some(prefix) = token.strip_suffix("-pre-ad-layout") {
        (e, prefix)
    } else if let Some(prefix) = token.strip_suffix("-pre-ad-center") {
        let Some(parent) = e.parent().and_then(ElementRef::wrap) else {
            return false;
        };
        (parent, prefix)
    } else {
        return false;
    };
    if prefix.is_empty()
        || NOISE.is_match(prefix)
        || !grid
            .parent()
            .and_then(ElementRef::wrap)
            .is_some_and(|p| p.value().name() == "article")
        || !named(grid, &format!("{prefix}-post-article-grid"))
    {
        return false;
    }
    let mut columns = grid.child_elements();
    let (Some(left), Some(center), Some(right), None) = (
        columns.next(),
        columns.next(),
        columns.next(),
        columns.next(),
    ) else {
        return false;
    };
    (e == grid || e == center)
        && left.value().name() == "aside"
        && named(right, &format!("{prefix}-side-ad"))
        && named(center, &format!("{prefix}-pre-ad-center"))
        && center.child_elements().take(8).any(|inner| {
            inner.value().name() == "div"
                && named(inner, &format!("{prefix}-article-inner"))
                && inner.child_elements().take(8).any(|body| {
                    named(body, &format!("{prefix}-article-body"))
                        && body
                            .child_elements()
                            .take(16)
                            .filter(|p| p.value().name() == "p")
                            .nth(1)
                            .is_some()
                })
        })
}

// An ad placement class can label a whole story column. Require the
// publisher's own summary in the lead and separate reporting beneath it.
// Other class tokens, nested slots and visibility are still checked.
fn story_column(e: ElementRef, token: &str) -> bool {
    if !token.contains("ad") {
        return false;
    }
    let mut placement = false;
    for word in token.split(['-', '_']) {
        match word {
            "ad" | "ads" => placement = true,
            _ if NOISE.is_match(word) => return false,
            _ => (),
        }
    }
    if !placement {
        return false;
    }
    let mut nodes = e.descendent_elements();
    let Some(lead) = nodes
        .by_ref()
        .take(32)
        .find(|n| matches!(n.value().name(), "h2" | "p"))
    else {
        return false;
    };
    let Some(root) = e.ancestors().filter_map(ElementRef::wrap).last() else {
        return false;
    };
    let Some(summary) = open_graph(root, "og:description") else {
        return false;
    };
    let excluded = |n: ElementRef<'_>| {
        super::hidden_control(n)
            || super::embedded::conflicting_region(n, "")
            || n.value().name() == "template"
    };
    let key = |s: &str| super::normalize(s).replace(['“', '”'], "\"");
    if summary.chars().nth(39).is_none()
        || open_graph(root, "og:type") != Some("article")
        || key(&super::filtered_text(lead, excluded)) != key(summary)
    {
        return false;
    }
    // The enclosing article must actually own the matched lead.
    for node in std::iter::once(lead).chain(lead.ancestors().filter_map(ElementRef::wrap)) {
        if excluded(node) {
            return false;
        }
        if node.value().name() == "article" {
            return e.ancestors().any(|a| a.id() == node.id())
                && nodes
                    .filter(|n| {
                        n.value().name() == "p" && n.text().flat_map(str::chars).nth(39).is_some()
                    })
                    .nth(1)
                    .is_some()
                && super::article_access(e, None) != Some(false);
        }
    }
    false
}

// A publisher can name an entire layout after its social or ad placement.
// Recover only the declared column on an otherwise empty page. Re-scoring
// the outer layout also admits its siblings and can displace a real story.
pub(super) fn public_column(doc: &super::Html, url: &str, language: &str) -> Option<String> {
    use super::{embedded, id_or_class, normalize};
    let root = doc.root_element();
    let mut bodies = root.descendent_elements().filter(|n| {
        super::article_body(*n) || n.value().classes().any(|c| c.ends_with("-article-content"))
    });
    let body = bodies.next()?;
    let mut headings = root
        .descendent_elements()
        .filter(|n| n.value().name() == "h1");
    let h = headings.next()?;
    let blocked = |e: ElementRef| {
        super::unrelated_detail(e)
            || super::restricted_region(e)
            || embedded::conflicting_labels(e, url)
    };
    let owner = |n: ElementRef| {
        n.ancestors()
            .filter_map(ElementRef::wrap)
            .find(|e| e.value().name() == "article")
            .map(|e| e.id())
    };
    let mut placement = false;
    for node in body.ancestors().filter_map(ElementRef::wrap).chain([body]) {
        if blocked(node) {
            return None;
        }
        placement |= id_or_class(node).any(|s| {
            s.split(['-', '_', ' '])
                .any(|w| matches!(w, "social" | "ads" | "ad"))
        });
    }
    if !placement
        || bodies.next().is_some()
        || headings.next().is_some()
        || owner(h).is_some_and(|id| Some(id) != owner(body))
        || h.ancestors()
            .filter_map(ElementRef::wrap)
            .chain([h])
            .any(blocked)
        || embedded::unique_meta(root, url, "og:type")? != "article"
        || (!url.is_empty() && embedded::conflicting_url(root, url))
        || embedded::disputed_publication(root, url)
    {
        return None;
    }
    let heading = super::visible_heading(h, &Default::default()).replace('\u{2060}', "");
    let suffix = embedded::unique_meta(root, url, "og:title")?.strip_prefix(&heading)?;
    if heading.is_empty()
        || !(suffix.is_empty() || suffix.starts_with(" - ") || suffix.starts_with(" | "))
    {
        return None;
    }
    let summary = normalize(embedded::unique_meta(root, url, "og:description")?);
    let invalid = |n: ElementRef| {
        blocked(n) || n.value().name() == "article" || id_or_class(n).any(|v| NOISE.is_match(v))
    };
    let mut paragraphs = body
        .descendent_elements()
        .filter(|n| n.value().name() == "p")
        .filter(|p| {
            !p.ancestors()
                .filter_map(ElementRef::wrap)
                .take_while(|e| *e != body)
                .any(invalid)
                && !p.descendants().filter_map(ElementRef::wrap).any(invalid)
        })
        .filter(|p| p.text().any(|s| !s.trim().is_empty()));
    let first = paragraphs.next()?;
    let lead = normalize(&first.text().collect::<String>());
    summary.chars().nth(39)?;
    lead.chars().nth(39)?;
    if !(lead.starts_with(&summary) || summary.starts_with(&lead)) {
        return None;
    }
    let rest = paragraphs.map(|p| p.html()).collect::<String>();
    if rest.is_empty() {
        return None;
    }
    let story = super::public_body(&format!("{}{rest}", first.html()), language);
    // Text nodes omit <br>, which the article parser keeps as a new line.
    let mut start = story.chars().filter(|c| !c.is_whitespace());
    lead.chars()
        .filter(|c| !c.is_whitespace())
        .all(|c| start.next() == Some(c))
        .then_some(story)
}
