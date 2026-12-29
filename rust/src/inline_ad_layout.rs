//! Layout names can describe controls placed alongside the main report.
use super::NOISE;
use scraper::ElementRef;

// A sharing rail and the actual article can be siblings in either order.
// Exempt only their joint layout label. The rail, the body and any other
// class on the layout still pass through the regular visibility checks.
pub(super) fn sharing_columns(layout: ElementRef, token: &str) -> bool {
    if layout.value().name() != "div" {
        return false;
    }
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
