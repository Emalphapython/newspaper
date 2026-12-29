// A feed of unrelated cards can outweigh a short report. Require publisher
// corroboration of the headline and the opening before changing the winner.
use super::*;

// Infinite-scroll pages sometimes mark only the requested story as an
// article. A separate H2 is evidence for another story only when this
// article also links that exact headline to a different page.
pub(super) fn linked_neighbor(
    rows: &[Passage],
    doc: &Html,
    winner: ElementRef,
    heading: ElementRef,
    url: &str,
) -> Option<(NodeId, NodeId)> {
    let (owner, _) = headline_article(heading)?;
    let element = |id| doc.tree.get(id).and_then(ElementRef::wrap);
    let here = story_section(heading)?;
    let there = story_section(winner)?;
    if here == there || here.parent() != there.parent() {
        return None;
    }
    // Withheld paragraphs are deliberately absent from rows. They still
    // prevent proving that the selected article is a complete replacement.
    if element(owner)?
        .descendent_elements()
        .any(|n| visibility_attrs(n).withheld)
    {
        return None;
    }
    // A marked continuation or another explicitly identified body takes
    // precedence over clues from the section heading.
    if std::iter::once(winner)
        .chain(winner.ancestors().filter_map(ElementRef::wrap))
        .any(|n| {
            article_body(n)
                || [
                    "data-article-id",
                    "itemid",
                    "data-page-url",
                    "data-story-url",
                    "data-url",
                ]
                .iter()
                .any(|k| n.attr(k).is_some())
        })
    {
        return None;
    }
    let other = there
        .descendent_elements()
        .find(|n| matches!(n.value().name(), "p" | "h1" | "h2"))?;
    if other.value().name() != "h2"
        || !corroborating_node(other, url, true)
        || !corroborating_node(heading, url, true)
    {
        return None;
    }
    let title = normalize(&other.text().collect::<String>());
    title.chars().nth(11)?;
    let mut prose = rows.iter().filter(|p| {
        p.article == Some(owner)
            && p.paragraph
            && p.score > 0
            && p.unlinked
            && p.text.chars().nth(39).is_some()
    });
    let lead = prose.next()?;
    let second = prose.find(|p| p.text != lead.text)?;
    let group = element(*lead.groups.first()?)?;
    if second.groups.first() != lead.groups.first() || story_section(group)? != here {
        return None;
    }
    let root = doc.root_element();
    if !links_elsewhere(root, group, &title, url) || !corroborating_node(group, url, false) {
        return None;
    }
    let name = embedded::unique_meta(root, url, "og:title")?;
    if title == name || embedded::disputed_publication_with(root, url, &["isMembersOnly"]) {
        return None;
    }
    let embedded::ArticleRecord::Single(Some(body)) = embedded::matching_report(doc, name, url)
    else {
        return None;
    };
    // Use script text only as corroboration. Bound the total search work.
    let body = normalize(&body.replace("&nbsp;", " "));
    if body.len().saturating_mul(rows.len()) > 8 * 1024 * 1024
        || !body.contains(&lead.text)
        || !body.contains(&second.text)
    {
        return None;
    }
    for p in rows {
        if p.article == Some(owner) {
            if p.paragraph
                && p.score > 0
                && !p.groups.contains(&group.id())
                && !heading_tag(element(p.id)?.value().name())
            {
                return None;
            }
        } else if !p.text.is_empty()
            && p.text != title
            && (p.text.contains(&lead.text)
                || p.text.contains(&second.text)
                || body.contains(&p.text)
                || p.text == name)
            && story_section(element(p.id)?) == Some(there)
        {
            // An updated copy can repeat the opening outside the winning block.
            return None;
        }
    }
    Some((group.id(), owner))
}

fn story_section(node: ElementRef<'_>) -> Option<ElementRef<'_>> {
    node.ancestors()
        .filter_map(ElementRef::wrap)
        .find(|v| v.value().name() == "section")
}

fn corroborating_node(e: ElementRef, url: &str, heading: bool) -> bool {
    e.descendants()
        .chain(e.ancestors())
        .filter_map(ElementRef::wrap)
        .all(|n| {
            (!heading || n.value().name() != "a")
                && !owner_layout::article_conflict(n, url)
                && n.attr("data-story-url").is_none_or(|v| v == url)
        })
}

fn links_elsewhere(root: ElementRef, group: ElementRef, title: &str, url: &str) -> bool {
    let Ok(page) = url::Url::parse(url) else {
        return false;
    };
    let Some(link) = group
        .descendent_elements()
        .find(|e| e.value().name() == "a" && normalize(&e.text().collect::<String>()) == title)
    else {
        return false;
    };
    let Some(to) = linked_destination(&page, link) else {
        return false;
    };
    let continuation = |link: ElementRef| {
        link.attr("rel").is_some_and(|v| {
            v.split_ascii_whitespace().any(|r| {
                matches!(
                    r.to_ascii_lowercase().as_str(),
                    "next" | "prev" | "alternate" | "amphtml" | "canonical"
                )
            })
        })
    };
    // Query variants, fragments and continuations can be the same story.
    !to.path()
        .strip_prefix(page.path().trim_end_matches('/'))
        .is_some_and(|suffix| suffix.is_empty() || suffix.starts_with('/'))
        && !continuation(link)
        && link.attr("download").is_none()
        && !root.descendent_elements().any(|e| {
            e.value().name() == "base"
                || e.value().name() == "link"
                    && continuation(e)
                    && linked_destination(&page, e).as_ref() == Some(&to)
        })
}

// A second article loaded on scroll can have no headline of its own. Its
// length is a poor signal when the page title identifies another article.
pub(super) fn page_article<'a>(
    rows: &[Passage],
    doc: &Html,
    headings: &[ElementRef],
    title: &'a str,
    segments: &HashSet<&str>,
    url: &str,
) -> Option<(NodeId, &'a str)> {
    if !(1..=64).contains(&headings.len()) || title.is_empty() {
        return None;
    }
    let mut articles = rows
        .iter()
        .filter(|p| p.score > 0)
        .filter_map(|p| p.article);
    let first = articles.next()?;
    if !articles.any(|id| id != first) {
        return None;
    }
    let root = doc.root_element();
    // A hyphen may be part of the actual headline. Strip a suffix only
    // when it names the publisher, and keep the intact title as a match.
    let full = title.split(" | ").next()?;
    let branded = full.rsplit_once(" - ").filter(|(_, site)| {
        !site.is_empty() && embedded::unique_meta(root, url, "og:site_name") == Some(*site)
    });
    let mut matches = headings.iter().filter_map(|h| {
        let visible = visible_heading(*h, segments);
        let name = if visible == full { full } else { branded?.0 };
        (visible == name).then_some((*h, name))
    });
    let (h, name) = matches.next()?;
    name.chars().nth(11)?;
    if matches.next().is_some() {
        return None;
    }
    let declared = open_graph(root, "og:url");
    let address = embedded::permalink(url, declared);
    let page = std::cell::LazyCell::new(|| url::Url::parse(address).ok());
    let points_here = |a| {
        page.as_ref()
            .is_some_and(|p| linked_destination(p, a).is_some_and(|to| to == *p))
    };
    let mut links = h.descendent_elements().filter(|e| e.value().name() == "a");
    if let Some(link) = links.next() {
        if links.next().is_some()
            || !points_here(link)
            || declared != Some(address)
            || visible_heading(link, segments) != name
            || root
                .descendent_elements()
                .any(|e| e.value().name() == "base")
        {
            return None;
        }
    }
    let mut owner = None;
    for e in std::iter::once(h).chain(h.ancestors().take(16).filter_map(ElementRef::wrap)) {
        let conflict = if e.value().name() == "article" && name == full {
            owner_layout::article_conflict(e, address)
        } else {
            owner_layout::uncertain_source(e, address)
        };
        if conflict || named(e, "sidebar") || named(e, "author-bio") {
            return None;
        }
        match e.value().name() {
            "article" if owner.is_none() => owner = Some(e),
            "article" | "a" | "figure" | "figcaption" => return None,
            _ => {}
        }
    }
    let adjacent = owner.is_none();
    let owner = owner.or_else(|| next_element(h).filter(|e| e.value().name() == "article"))?;
    if (adjacent && owner_layout::uncertain_source(owner, address))
        || !url.is_empty()
            && embedded::conflicting_url_with_alias(root, address, |link| link == url)
    {
        return None;
    }
    let mut prose = rows.iter().filter(|p| {
        p.article == Some(owner.id())
            && p.score > 0
            && p.unlinked
            && p.paragraph
            && p.text.chars().nth(39).is_some()
            && !p.text.ends_with("...")
            && !p.text.ends_with('…')
            && doc.tree.get(p.id).is_some_and(|node| {
                !node
                    .descendants()
                    .filter_map(ElementRef::wrap)
                    .any(|e| matches!(e.value().name(), "img" | "figcaption"))
            })
    });
    let lead = prose.next()?;
    let second = prose.find(|p| p.text != lead.text)?;
    let description = open_graph(root, "og:description");
    // A standalone heading needs independent evidence from its neighbor.
    // Otherwise the headline must introduce the prose, not follow it.
    let mut introduced = adjacent && description == Some(lead.text.as_str());
    for e in owner
        .descendent_elements()
        .take_while(|n| n.id() != lead.id)
    {
        let tag = e.value().name();
        if adjacent && (matches!(tag, "h1" | "p" | "a") || heading_tag(tag))
            || heading_tag(tag) && e.child_elements().any(|a| a.value().name() == "a")
        {
            return None;
        }
        introduced |= e == h;
    }
    if !introduced {
        return None;
    }
    let sidebar = |e: ElementRef| {
        e.ancestors()
            .take(24)
            .filter_map(ElementRef::wrap)
            .any(|n| n.value().name() == "aside" || named(n, "sidebar"))
    };
    if root.descendants().filter_map(ElementRef::wrap).any(|e| {
        if heading_tag(e.value().name())
            && e.child_elements()
                .any(|a| a.value().name() == "a" && points_here(a))
        {
            return !sidebar(e)
                && e.ancestors()
                    .take(24)
                    .filter_map(ElementRef::wrap)
                    .find(|n| n.value().name() == "article")
                    .is_some_and(|n| n != owner);
        }
        e.value().name() == "meta"
            && (e.attr("property") == Some("og:title") || e.attr("name") == Some("og:title"))
            && e.attr("content").is_some_and(|s| {
                let reported = s.trim().split(" | ").next();
                reported != Some(name) && reported != Some(full)
            })
    }) {
        return None;
    }
    // A separate edition can repeat background verbatim. A shared lead,
    // an extended second paragraph or the page description still vetoes
    // replacing a longer copy with a preview.
    let edition = std::cell::LazyCell::new(|| linked_edition(root, owner, name, address));
    if rows.iter().any(|p| {
        p.article.is_some()
            && p.article != Some(owner.id())
            && (p.text.starts_with(&lead.text)
                || (p.text.starts_with(&second.text)
                    && (p.text != second.text || p.article != *edition))
                || (p.text.chars().nth(39).is_some() && description == Some(p.text.as_str())))
            && !doc
                .tree
                .get(p.id)
                .and_then(ElementRef::wrap)
                .is_some_and(sidebar)
    }) {
        return None;
    }
    let caption = |p: &Passage| {
        doc.tree.get(p.id).is_some_and(|n| {
            n.ancestors()
                .filter_map(ElementRef::wrap)
                .any(|e| matches!(e.value().name(), "figure" | "figcaption"))
        })
    };
    // Preserve a parent with its own reporting, even if the publisher
    // also describes a short summary in its metadata.
    if caption(lead) || caption(second) {
        if let Some(id) = corroborated_child(doc, owner, rows, name, address) {
            return Some((id, name));
        }
    }
    Some((owner.id(), name))
}

// Require the sibling's own opening headline to link this exact title
// elsewhere. A reference inside the prose cannot identify its owner.
fn linked_edition(root: ElementRef, owner: ElementRef, name: &str, url: &str) -> Option<NodeId> {
    let parent = owner.parent().and_then(ElementRef::wrap)?;
    let mut peers = parent
        .child_elements()
        .filter(|n| *n != owner && n.value().name() == "article");
    let peer = peers.next()?;
    if peers.next().is_some() {
        return None;
    }
    let mut opening = peer
        .descendent_elements()
        .filter(|e| *e != peer)
        .take_while(|n| n.value().name() != "p")
        .filter(|n| matches!(n.value().name(), "a" | "article" | "h1"));
    let link = opening.next()?;
    let heading = link.parent().and_then(ElementRef::wrap)?;
    (link.value().name() == "a"
        && opening.next().is_none()
        && heading_tag(heading.value().name())
        && heading.parent()?.id() == peer.id()
        && normalize(&heading.text().collect::<String>()) == name
        && corroborating_node(heading, url, false)
        && links_elsewhere(root, heading, name, url))
    .then_some(peer.id())
}

// The owner can wrap a headline, a deck and a photo around a nested
// report. Use the declared body as evidence for the visible paragraphs,
// never as the source of missing text.
fn corroborated_child(
    doc: &Html,
    owner: ElementRef,
    rows: &[Passage],
    name: &str,
    address: &str,
) -> Option<NodeId> {
    let mut nested = owner
        .child_elements()
        .filter(|e| e.value().name() == "article");
    let child = nested.next()?;
    // A correction can appear on either side of the nested report.
    // Preserve all opening paragraphs and any further reporting, while
    // allowing short navigation labels after the article.
    let mut passages = rows.iter();
    let opening = passages
        .by_ref()
        .take_while(|p| p.article != Some(child.id()))
        .filter(|p| p.article == Some(owner.id()))
        .count();
    if opening != 2
        || passages.any(|p| {
            p.article == Some(owner.id())
                && (p.sentence || p.unlinked && p.text.chars().nth(39).is_some())
        })
        || nested.next().is_some()
        || embedded::disputed_publication(doc.root_element(), address)
        || owner_layout::uncertain_source(child, address)
        // Only a heading in the column can introduce its direct paragraphs.
        // A nested card's link belongs to that card.
        || child.descendent_elements().any(|e| {
            e.value().name() == "h1"
                || e.parent().is_some_and(|p| p.id() == child.id())
                    && owner_layout::linked_heading(e)
        })
    {
        return None;
    }
    let embedded::ArticleRecord::Single(Some(body)) = embedded::matching_report(doc, name, address)
    else {
        return None;
    };
    let mut lines = Vec::new();
    for p in rows.iter().filter(|p| p.article == Some(child.id())) {
        let e = doc.tree.get(p.id).and_then(ElementRef::wrap)?;
        if e.parent()?.id() != child.id()
            || e.descendants()
                .filter_map(ElementRef::wrap)
                .any(|n| owner_layout::uncertain_source(n, address))
        {
            return None;
        }
        match e.value().name() {
            "p" => lines.push(p.text.as_str()),
            tag if heading_tag(tag) && p.unlinked => (),
            _ => return None,
        }
    }
    (lines
        .iter()
        .filter(|line| line.chars().nth(39).is_some())
        .nth(1)
        .is_some()
        && normalize(&lines.join(" ")) == normalize(&body))
    .then_some(child.id())
}

pub(super) fn recover(
    doc: &Html,
    html: &str,
    url: &str,
    article: &Article,
    markers: &markers::Markers,
) -> Option<String> {
    let root = doc.root_element();
    let elements = || root.descendants().filter_map(ElementRef::wrap);
    if !article.text.is_empty() && has_widget(markers) {
        if let Some(replacement) = widget_replacement(doc, html, article, markers) {
            return Some(replacement);
        }
    }
    if markers.breach_wall_wrapper && access_denied(html) {
        let selected = normalize(&article.text);
        if elements()
            .filter(|e| {
                e.value()
                    .classes()
                    .any(|s| s.ends_with("BreachWallWrapper"))
            })
            .any(|e| {
                let menu = normalize(&e.text().collect::<Vec<_>>().join(" "));
                menu.contains(&selected) || article.text.lines().all(|line| menu.contains(line))
            })
        {
            return Some(String::new());
        }
    }
    let title = open_graph(root, "og:title")?.trim();
    let description = open_graph(root, "og:description")?.trim();
    if let Some(body) = panel_report(doc, html, article, title, description, markers) {
        return Some(body);
    }
    if !article.title.is_empty()
        && title.starts_with(&article.title)
        && description.chars().nth(59).is_some()
        && !article.text.contains(description)
    {
        if let Some(text) = confirmed_report(root, article, description) {
            // A public header excerpt must match the published summary in full.
            // Unrelated premium navigation does not restrict visible chart prose.
            if !recovery_locked(doc, html)
                && (!access_denied(html) || (text == description && markers.article_header_excerpt))
            {
                return Some(text);
            }
        }
    }
    if !description.is_empty() {
        if let Some(body) = displaced(root, article, title, description) {
            if !recovery_locked(doc, html) && !embedded_restricted(doc, html) {
                return Some(body);
            }
        }
    }
    if title.is_empty()
        || title != article.title
        || description.chars().nth(39).is_none()
        || article.text.contains(description)
    {
        return None;
    }
    if markers.n_details
        && html.contains("n_head")
        && !recovery_locked(doc, html)
        && !embedded_restricted(doc, html)
    {
        return streamed(root, title, description);
    }
    let empty = HashSet::new();
    let visible = |e: ElementRef| {
        std::iter::once(e)
            .chain(e.ancestors().filter_map(ElementRef::wrap))
            .all(public_element)
    };
    let mut headings = elements().filter(|e| e.value().name() == "h1" && visible(*e));
    let heading = headings.next()?;
    if headings.next().is_some() {
        return None;
    }
    let displayed = visible_heading(heading, &empty);
    // Separate paragraph wrappers can leave a single section as the winner.
    if markers.text_paragraph {
        let page = layout_recovery::Page::new(doc, url);
        if let Some(body) = anchored_sections(heading, article, &displayed, &page) {
            if !recovery_locked(doc, html) && !embedded_restricted(doc, html) {
                return Some(body);
            }
        }
    }
    if displayed != title {
        return None;
    }
    if heading.attr("data-testid") == Some("video-title") {
        let panel = heading.ancestors().nth(1).and_then(ElementRef::wrap)?;
        let p = panel
            .child_elements()
            .find(|p| p.attr("data-testid") == Some("video-abstract") && visible(*p))?;
        let text = visible_heading(p, &empty);
        return (text == description).then_some(text);
    }
    let mut bodies = elements().filter(|e| named(*e, "articleView") && visible(*e));
    let body = bodies.next()?;
    if bodies.next().is_some() {
        return None;
    }
    let mut lines = Vec::new();
    let mut before_prose = true;
    for child in body.child_elements().filter(|e| public_element(*e)) {
        // HTML5 closes a paragraph when it encounters a section. Preserve
        // the deck and its line breaks when the publisher confirms it below.
        if lines.is_empty()
            && child.value().name() == "section"
            && article_body(body)
            && child.child_elements().all(|c| c.value().name() == "br")
        {
            lines.extend(child.text().map(normalize).filter(|s| !s.is_empty()));
        } else if child.value().name() == "p" {
            let line = visible_heading(child, &empty);
            if !line.is_empty() {
                before_prose = false;
                lines.push(line);
            }
        } else if before_prose {
            if let Some(caption) = child
                .child_elements()
                .find(|e| named(*e, "img_box_desc") && public_element(*e))
            {
                lines.push(visible_heading(caption, &empty));
            }
        }
    }
    let text = lines.join("\n\n");
    (!before_prose
        && lines.len() >= 3
        && lines.concat().starts_with(description)
        && !article.text.contains(&lines[1]))
    .then_some(text)
}

fn has_market_panel(markers: &markers::Markers) -> bool {
    markers.data_pasar_table && markers.paywall
}

pub(super) fn has_widget(markers: &markers::Markers) -> bool {
    markers.ticker_list && markers.post_content
        || markers.visitor_txt && markers.article_body_text
        || markers.article_chapo && markers.card_body
        || has_market_panel(markers)
}

// A widget can win even with a clearly marked story. Require every selected
// line to come from that widget and corroborate visible prose independently.
fn widget_replacement(
    doc: &Html,
    html: &str,
    article: &Article,
    markers: &markers::Markers,
) -> Option<String> {
    let root = doc.root_element();
    let elements = || root.descendants().filter_map(ElementRef::wrap);
    let compact = |s: &str| s.split_whitespace().collect::<String>();
    let lines: Vec<_> = article
        .text
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(compact)
        .collect();
    let owns = |e: ElementRef| {
        let content = compact(&e.text().collect::<String>());
        !lines.is_empty() && lines.iter().all(|l| content.contains(l))
    };
    if has_market_panel(markers) && access_denied(html) {
        let panels: Vec<_> = elements()
            .filter(|e| {
                named(*e, "paywall")
                    || (e.value().name() == "table" && named(*e, "data-pasar__table"))
            })
            .map(|e| compact(&e.text().collect::<String>()))
            .collect();
        if lines
            .iter()
            .all(|line| panels.iter().any(|panel| panel.contains(line)))
        {
            return Some(String::new());
        }
    }
    let desc = normalize(open_graph(root, "og:description")?);
    if desc.chars().nth(24).is_none() || article.title.is_empty() {
        return None;
    }
    let empty = HashSet::new();
    let clean = |n: ElementRef| {
        !hidden(n, true, &empty, false, false) && !unrelated_detail(n) && !named(n, "paywall")
    };
    let visible = |e: ElementRef| {
        clean(e)
            && e.ancestors().filter_map(ElementRef::wrap).all(clean)
            && e.descendants().filter_map(ElementRef::wrap).all(clean)
    };
    if markers.article_chapo && elements().any(|e| named(e, "Card-body") && owns(e)) {
        // A separate public standfirst may precede a locked story.
        // Mobile and desktop copies may coexist. Try every matching
        // opening before returning an empty body for the caller to retry.
        let mut hidden_copy = false;
        let description = desc.replace('’', "'");
        for lead in elements().filter(|e| named(*e, "Article-chapo")) {
            let Some(header) = lead.prev_siblings().find_map(ElementRef::wrap) else {
                continue;
            };
            if !named(header, "Article-header")
                || !header.descendent_elements().any(|e| {
                    e.value().name() == "h1" && visible_heading(e, &empty) == article.title
                })
            {
                continue;
            }
            if !visible(lead) {
                hidden_copy = true;
                continue;
            }
            let text = visible_heading(lead, &empty);
            if text.replace('’', "'") == description {
                return Some(text);
            }
        }
        return hidden_copy.then(String::new);
    }
    if normalize(open_graph(root, "og:title")?) != article.title {
        return None;
    }
    let mut stories = elements().filter(|e| {
        e.value().name() == "article"
            && !e
                .ancestors()
                .filter_map(ElementRef::wrap)
                .any(|n| n.value().name() == "article")
    });
    let story = stories.next()?;
    if stories.next().is_some() {
        return None;
    }
    if markers.visitor_txt {
        let visitor = story
            .child_elements()
            .find(|e| named(*e, "visitor") && owns(*e))?;
        let body = visitor.prev_siblings().find_map(ElementRef::wrap)?;
        if !named(body, "article-body") {
            return None;
        }
        let wrapper = body
            .child_elements()
            .find(|e| named(*e, "article-body__text"))?;
        let p = wrapper.child_elements().next()?;
        if recovery_locked(doc, html) || !visible(p) {
            return Some(String::new());
        }
        let lead = visible_heading(p, &empty);
        // Some publishers advertise a paywalled continuation. Accept only
        // the single summary paragraph preceding the registration panel.
        let scoped = || {
            elements()
                .filter(|e| {
                    e.value().name() == "script" && e.attr("type") == Some("application/ld+json")
                })
                .filter_map(|e| serde_json::from_str::<serde_json::Value>(&e.inner_html()).ok())
                .any(|v| {
                    v.pointer("/hasPart/cssSelector").and_then(|v| v.as_str()) == Some(".paywall")
                })
        };
        return (wrapper.child_elements().nth(1).is_none()
            && (!access_denied(html)
                || (desc.ends_with('…') && scoped() && lead.chars().count() <= 220))
            && p.value().name() == "p"
            && lead.starts_with(desc.trim_end_matches('…')))
        .then_some(lead);
    }
    if recovery_locked(doc, html)
        || access_denied(html)
        || !elements().any(|e| {
            named(e, "ticker__list") && owns(e) && !e.ancestors().any(|n| n.id() == story.id())
        })
    {
        return None;
    }
    let mut bodies = story
        .descendent_elements()
        .filter(|e| named(*e, "post-content"));
    let body = bodies.next()?;
    if bodies.next().is_some() {
        return None;
    }
    let paragraphs: Vec<_> = body
        .child_elements()
        .filter(|e| e.value().name() == "p" && visible(*e))
        .map(|p| visible_heading(p, &empty))
        .filter(|s| !s.is_empty())
        .collect();
    (paragraphs.len() >= 2 && paragraphs[0] == desc).then(|| paragraphs.join("\n\n"))
}

// Only displace prose when the selection belongs to a widget, or a
// publisher explicitly presents a sequence of photos as the report.
fn panel_report(
    doc: &Html,
    html: &str,
    article: &Article,
    title: &str,
    description: &str,
    markers: &markers::Markers,
) -> Option<String> {
    let table_layout = markers.article_data_table && markers.custom_excerpt;
    let collapse_layout = markers.o_lt_show_main && markers.c_collapse_content;
    let registration_layout = markers.register_login && markers.post_excerpt;
    if !(table_layout
        || collapse_layout
        || markers.photostory_view
        || registration_layout
        || markers.header_style_display_contents && markers.paragraph_wrapper_end
        || markers.login_signage && markers.article_summary
        || markers.weather_widget && article.text.contains('℃'))
    {
        return None;
    }
    let empty = HashSet::new();
    let elements = || {
        doc.root_element()
            .descendants()
            .filter_map(ElementRef::wrap)
    };
    let public = |e: ElementRef| {
        std::iter::once(e)
            .chain(e.ancestors().filter_map(ElementRef::wrap))
            .all(|a| {
                !hidden(a, true, &empty, false, false)
                    && !unrelated_detail(a)
                    && !id_or_class(a).any(|v| RESTRICTED.is_match(v))
                    && !named(a, "teaser")
            })
    };
    if article.title.is_empty()
        || normalize(title) != article.title
        || description.chars().nth(39).is_none()
        || article.text.is_empty()
        || recovery_locked(doc, html)
    {
        return None;
    }
    if table_layout {
        let mut tables =
            elements().filter(|e| e.value().name() == "table" && named(*e, "article-data-table"));
        let table = tables.next()?;
        let ancestors = || table.ancestors().filter_map(ElementRef::wrap);
        let story = ancestors().find(|e| e.value().name() == "article")?;
        let content = ancestors().find(|e| named(*e, "article-rich-content"))?;
        let header = story
            .child_elements()
            .find(|e| e.value().name() == "header")?;
        let excerpt = header
            .descendants()
            .filter_map(ElementRef::wrap)
            .find(|e| named(*e, "custom-excerpt"))?;
        if tables.next().is_some()
            || !public(excerpt)
            || excerpt.child_elements().next().is_some()
            || visible_heading(excerpt, &empty) != description
            || embedded_restricted(doc, html)
            || !public(table)
            || article.text.contains(description)
        {
            return None;
        }
        let mut lines = vec![description.to_owned()];
        let section = content
            .child_elements()
            .find(|e| e.value().name() == "section")?;
        let mut ranked = false;
        let mut anchored = false;
        for block in section
            .child_elements()
            .filter(|e| e.value().name() == "div" && public(*e))
        {
            for item in block.child_elements().filter(|e| public(*e)) {
                if item.child_elements().any(|e| e == table) {
                    for row in table
                        .child_elements()
                        .flat_map(|e| e.child_elements())
                        .filter(|e| e.value().name() == "tr")
                    {
                        let cells = row.child_elements().collect::<Vec<_>>();
                        if cells.len() != 2
                            || row.descendants().filter_map(ElementRef::wrap).any(|e| {
                                !matches!(e.value().name(), "tr" | "td" | "th" | "p") || !public(e)
                            })
                        {
                            return None;
                        }
                        ranked = true;
                        lines.push(format!(
                            "{}: {}",
                            visible_heading(cells[0], &empty),
                            visible_heading(cells[1], &empty)
                        ));
                    }
                } else if matches!(item.value().name(), "p" | "h3")
                    && item.child_elements().all(|e| {
                        e.value().name() == "strong"
                            && public(e)
                            && e.child_elements().next().is_none()
                    })
                {
                    let line = visible_heading(item, &empty);
                    if line.is_empty() {
                        continue;
                    }
                    if !anchored && item.value().name() == "h3" && article.text.contains(&line) {
                        lines.push(article.text.clone());
                        anchored = true;
                    } else if !article.text.contains(&line) {
                        lines.push(line);
                    }
                }
            }
        }
        return (ranked && anchored).then(|| lines.join("\n\n"));
    }
    if collapse_layout && !embedded_restricted(doc, html) {
        let mut mains = elements().filter(|e| named(*e, "o-lt-show__main"));
        let main = mains.next()?;
        let story = main
            .ancestors()
            .filter_map(ElementRef::wrap)
            .find(|e| e.value().name() == "article")?;
        let menu = story
            .descendants()
            .filter_map(ElementRef::wrap)
            .filter(|e| {
                e.value().name() == "h3"
                    && e.parent()
                        .and_then(ElementRef::wrap)
                        .is_some_and(|p| named(p, "c-expandable"))
            })
            .map(|e| visible_heading(e, &empty))
            .collect::<Vec<_>>();
        if mains.next().is_some() || menu.len() < 3 || menu.join("\n\n") != article.text {
            return None;
        }
        // Like a transcript, a collapsed FAQ is public only via an enabled
        // control bound in both directions to the adjacent answer.
        let mut lines = Vec::new();
        let mut ids = HashSet::new();
        for group in main
            .descendants()
            .filter_map(ElementRef::wrap)
            .filter(|e| named(*e, "c-collapse"))
        {
            let mut children = group.child_elements();
            let button = children.next()?;
            let answer = children.next()?;
            let content = answer.child_elements().next()?;
            let p = content.child_elements().next()?;
            if !public(group)
                || button.value().name() != "button"
                || hidden_control(button)
                || [button, answer].into_iter().any(blocked_panel)
                || !ids.insert(button.attr("id")?.trim())
                || !ids.insert(answer.attr("id")?.trim())
                || ids.contains("")
                || button.attr("disabled").is_some()
                || button
                    .attr("aria-disabled")
                    .is_some_and(|v| v.trim().eq_ignore_ascii_case("true"))
                || button.attr("aria-expanded") != Some("false")
                || button.attr("aria-controls") != Some(answer.attr("id")?)
                || answer.attr("aria-labelledby") != Some(button.attr("id")?)
                || !named(answer, "c-collapse__content")
                || hidden_layout(answer)
                || noneditorial_detail(answer)
                || answer.attr("aria-hidden") != Some("true")
                || !named(content, "c-content")
                || p.value().name() != "p"
                || content.child_elements().nth(1).is_some()
                || std::iter::once(content)
                    .chain(content.descendants().filter_map(ElementRef::wrap))
                    .any(|e| {
                        !matches!(e.value().name(), "div" | "p" | "span" | "a")
                            || hidden(e, true, &empty, false, false)
                            || unrelated_detail(e)
                    })
            {
                return None;
            }
            let question = visible_heading(button, &empty);
            if !question.ends_with('?') {
                return None;
            }
            lines.push(question);
            lines.push(visible_heading(p, &empty));
        }
        return (lines.len() >= 6).then(|| lines.join("\n\n"));
    }
    // The registration modal can contain several headings of its own.
    // Replace it only when every selected line belongs to the same modal.
    if registration_layout {
        let mut excerpts = elements().filter(|e| named(*e, "post-excerpt"));
        let excerpt = excerpts.next()?;
        let story = excerpt.parent().and_then(ElementRef::wrap)?;
        let heading = excerpt.prev_siblings().find_map(ElementRef::wrap)?;
        let headline = heading.child_elements().next()?;
        if excerpts.next().is_some()
            || story.value().name() != "article"
            || !named(heading, "post-headline")
            || !heading_tag(headline.value().name())
            || !public(headline)
            || visible_heading(headline, &empty) != article.title
            || !public(excerpt)
            || excerpt.child_elements().next().is_some()
            || visible_heading(excerpt, &empty) != description
            || embedded_restricted(doc, html)
        {
            return None;
        }
        return elements()
            .filter(|e| named(*e, "register-login"))
            .any(|dialog| {
                let copy = normalize(&dialog.text().collect::<Vec<_>>().join(" "));
                article.text.lines().all(|line| copy.contains(line))
            })
            .then(|| visible_heading(excerpt, &empty));
    }
    let mut headings = elements().filter(|e| e.value().name() == "h1");
    let head = headings.next()?;
    let headline = visible_heading(head, &empty);
    if headings.next().is_some()
        || !public(head)
        || headline.is_empty()
        || !article.title.starts_with(&headline)
    {
        return None;
    }
    let selected = normalize(&article.text);
    let contains_selection =
        |e: ElementRef| normalize(&e.text().collect::<Vec<_>>().join(" ")).contains(&selected);
    let ancestors = || head.ancestors().filter_map(ElementRef::wrap);
    if markers.login_signage {
        // A paid continuation may follow the public summary. Read only
        // plain text and breaks matching the entire published description.
        let story = ancestors().find(|e| e.value().name() == "article")?;
        let mut summaries = story
            .descendants()
            .filter_map(ElementRef::wrap)
            .filter(|e| e.value().name() == "p" && named(*e, "article-summary"));
        let summary = summaries.next()?;
        let body = summary.parent().and_then(ElementRef::wrap)?;
        if summaries.next().is_some()
            || !named(body, "article-body")
            || !public(summary)
            || !summary
                .next_siblings()
                .filter_map(ElementRef::wrap)
                .any(|a| named(a, "login-signage") && contains_selection(a))
            || summary
                .child_elements()
                .any(|e| e.value().name() != "br" || e.value().attrs().next().is_some())
            || normalize(&summary.text().collect::<String>()) != normalize(description)
        {
            return None;
        }
        return Some(
            summary
                .text()
                .map(normalize)
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join("\n\n"),
        );
    }
    if embedded_restricted(doc, html) {
        return None;
    }
    let paragraph = |e: ElementRef| {
        e.value().name() == "p"
            && public(e)
            && e.descendants()
                .skip(1)
                .filter_map(ElementRef::wrap)
                .all(|span| {
                    matches!(
                        span.value().name(),
                        "strong" | "em" | "b" | "i" | "a" | "span"
                    ) && public(span)
                })
    };
    if let Some(story) = ancestors().find(|e| named(*e, "photostory-view")) {
        let mut bodies = story
            .descendants()
            .filter_map(ElementRef::wrap)
            .filter(|e| named(*e, "entry-body") && e.attr("data-role") == Some("content"));
        let body = bodies.next()?;
        let lead = body
            .prev_siblings()
            .filter_map(ElementRef::wrap)
            .find(|e| e.attr("data-role") == Some("sapo"))?;
        if bodies.next().is_some()
            || !public(lead)
            || lead.child_elements().next().is_some()
            || visible_heading(lead, &empty) != description
        {
            return None;
        }
        let mut lines = vec![description.to_owned()];
        for panel in body
            .child_elements()
            .take_while(|e| e.attr("data-type") == Some("simpleimage"))
        {
            let figure = panel
                .child_elements()
                .find(|e| e.value().name() == "figure")?;
            let caption = figure
                .child_elements()
                .find(|e| e.value().name() == "figcaption")?;
            let p = caption.child_elements().next()?;
            if !paragraph(p) || caption.child_elements().nth(1).is_some() {
                return None;
            }
            let line = visible_heading(p, &empty);
            line.chars().nth(59)?;
            lines.push(line);
        }
        // A gallery can introduce a longer article. Keep the existing
        // selection when it includes sustained prose outside the photos.
        // Boxed embeds (e.g. a conference promotion) are separate panels.
        let continuation = body
            .child_elements()
            .skip(lines.len() - 1)
            .flat_map(|panel| panel.descendants().filter_map(ElementRef::wrap))
            .filter(|p| {
                paragraph(*p)
                    && !p
                        .ancestors()
                        .filter_map(ElementRef::wrap)
                        .take_while(|a| *a != body)
                        .any(|a| a.attr("data-type") == Some("boxcontent"))
            })
            .map(|p| visible_heading(p, &empty))
            .filter(|line| line.chars().nth(39).is_some() && article.text.contains(line))
            .nth(1);
        return (lines.len() >= 4 && continuation.is_none()).then(|| lines.join("\n\n"));
    }
    // A lead in a separate wrapper can lose to the adjacent, longer
    // block. Both must use the same paragraph and container classes.
    if markers.header_style_display_contents
        && !article.text.contains(description)
        && headline == article.title
    {
        let story = ancestors().find(|e| e.value().name() == "article")?;
        for body in story
            .child_elements()
            .filter(|e| e.value().name() == "div" && e.attr("class").is_some())
        {
            let Some(wrapper) = body.prev_siblings().find_map(ElementRef::wrap) else {
                continue;
            };
            let Some(block) = wrapper.child_elements().next() else {
                continue;
            };
            if wrapper.value().name() != "div"
                || wrapper.child_elements().nth(1).is_some()
                || block.value().name() != "div"
                || block.attr("class") != body.attr("class")
                || block.child_elements().nth(1).is_some()
            {
                continue;
            }
            let lead = block.child_elements().next()?;
            if lead.attr("class").is_none()
                || lead.child_elements().next().is_some()
                || !paragraph(lead)
                || visible_heading(lead, &empty) != description
            {
                continue;
            }
            let mut prose = body.child_elements().filter(|e| e.value().name() == "p");
            let first = prose.next()?;
            if prose.next().is_some()
                && first.attr("class") == lead.attr("class")
                && paragraph(first)
                && article.text.lines().next() == Some(visible_heading(first, &empty).as_str())
            {
                return Some(format!("{description}\n\n{}", article.text));
            }
        }
    }
    if article.text.matches('℃').nth(2).is_none()
        || !elements().any(|e| named(e, "weather-widget") && contains_selection(e))
    {
        return None;
    }
    let mut bodies = elements().filter(|e| e.value().name() == "article" && article_body(*e));
    let body = bodies.next()?;
    if bodies.next().is_some() {
        return None;
    }
    let lines = body
        .child_elements()
        .filter(|e| paragraph(*e))
        .map(|p| visible_heading(p, &empty))
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>();
    let prefix = description.chars().take(16).collect::<String>();
    (lines.len() >= 3 && lines[0].starts_with(&prefix)).then(|| lines.join("\n\n"))
}

// These short reports compete with longer feeds and account dialogs.
// Require both a visible headline and a complete matching opening. Only
// the chart report continues inside the same paragraph after line breaks.
fn confirmed_report(root: ElementRef, article: &Article, description: &str) -> Option<String> {
    let title = article.title.as_str();
    let empty = HashSet::new();
    let visible = |e: ElementRef| {
        std::iter::once(e)
            .chain(e.ancestors().filter_map(ElementRef::wrap))
            .all(|a| {
                !hidden(a, true, &empty, false, false)
                    && !access_marker(a)
                    && !hidden_control(a)
                    && !matches!(a.value().name(), "aside" | "footer" | "form")
                    && !a
                        .attr("role")
                        .is_some_and(|role| role.eq_ignore_ascii_case("complementary"))
                    && !sponsored_element(a)
                    && !named(a, "body-article-full-content")
                    && !id_or_class(a).any(|v| {
                        RESTRICTED.is_match(v)
                            && !(named(a, "article-header__excerpt") && named(a, "__with-paywall"))
                    })
            })
    };
    let elements = || root.descendants().filter_map(ElementRef::wrap);
    let mut matches = elements()
        .filter(|e| e.value().name() == "p")
        .filter_map(|p| {
            let parent = p.parent().and_then(ElementRef::wrap)?;
            let card = named(p, "lead") && named(parent, "kotegTitle");
            let chart = named(p, "chartanalyse");
            if !(card
                || chart
                || parent.attr("data-ga-body").is_some()
                || (named(parent, "introduction")
                    && parent
                        .parent()
                        .and_then(ElementRef::wrap)
                        .is_some_and(|a| named(a, "article-header__excerpt"))))
                || !visible(p)
            {
                return None;
            }
            let mut raw = String::new();
            for child in p.children() {
                if let Some(t) = child.value().as_text() {
                    raw.push_str(t);
                } else if let Some(e) = ElementRef::wrap(child) {
                    match e.value().name() {
                        "br" if chart => raw.push('\n'),
                        "a" if chart && e.child_elements().next().is_none() && visible(e) => {
                            raw.extend(e.text())
                        }
                        _ => return None,
                    }
                }
            }
            let lines = raw
                .lines()
                .map(normalize)
                .filter(|l| !l.is_empty())
                .collect::<Vec<_>>();
            if lines.first()? != description {
                return None;
            }
            Some((card.then_some(parent), lines.join("\n\n")))
        });
    let (card, text) = matches.next()?;
    if matches.next().is_some() {
        return None;
    }
    let heading = |h: ElementRef| visible(h) && visible_heading(h, &empty) == title;
    let confirmed = match card {
        Some(c) => c
            .child_elements()
            .any(|h| h.value().name() == "h2" && heading(h)),
        None => elements().any(|h| h.value().name() == "h1" && heading(h)),
    };
    if !confirmed {
        return None;
    }
    // Unlabelled bodies also carry sustained prose. Two distinct long
    // paragraphs are stronger evidence than a matching teaser. Repeated
    // prompts and lists of short marketing labels do not qualify.
    let mut paragraphs = article.text.lines().filter(|s| s.chars().nth(59).is_some());
    if let Some(first) = paragraphs.next() {
        if paragraphs.any(|line| line != first) {
            return None;
        }
    }
    // A matching summary is not evidence that the selected article is
    // unrelated. Preserve prose already attributed to an editorial body.
    let selected_prose = elements().filter(|p| p.value().name() == "p").any(|p| {
        p.ancestors().filter_map(ElementRef::wrap).any(|a| {
            a.value().name() == "article"
                || article_body(a)
                || named(a, "entry-content")
                || named(a, "article-body")
        }) && visible(p)
            && !p
                .ancestors()
                .filter_map(ElementRef::wrap)
                .any(|a| named(a, "collapse"))
            && {
                let line = visible_heading(p, &empty);
                line.chars().nth(39).is_some() && article.text.contains(&line)
            }
    });
    (!selected_prose).then_some(text)
}

// Next.js streams long strings separately. Decode only plain paragraphs
// referenced by the matching story. Never execute script content.
fn streamed(root: ElementRef, title: &str, description: &str) -> Option<String> {
    let mut wire = String::new();
    for code in root
        .descendants()
        .filter_map(ElementRef::wrap)
        .filter(|s| s.value().name() == "script")
        .flat_map(|s| s.text())
    {
        if let Some(raw) = code
            .trim()
            .strip_prefix("self.__next_f.push([1,")
            .and_then(|s| s.strip_suffix("])"))
        {
            if raw.len() + wire.len() > 512 * 1024 {
                return None;
            }
            wire.push_str(&serde_json::from_str::<String>(raw).ok()?);
        }
    }
    // Only the minimal two-record format is anonymous. Richer records must
    // pass flight_article's route and publication checks, with no second try
    // based on a substring of a rejected record.
    let (key, encoded) = wire.split_once(":T")?;
    let (size, bytes) = encoded.split_once(',')?;
    let (raw, rest) = bytes.split_at_checked(usize::from_str_radix(size, 16).ok()?)?;
    let (id, row) = rest.split_once(':')?;
    let valid = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_hexdigit());
    if !valid(key) || !valid(id) || id == key || raw.contains('<') || !raw.starts_with("&lt;p") {
        return None;
    }
    let record: serde_json::Value = serde_json::from_str(row).ok()?;
    if record != serde_json::json!({"newsData":{"n_head":title,"n_details":format!("${key}")}}) {
        return None;
    }
    let decoded = Html::parse_fragment(raw)
        .root_element()
        .text()
        .collect::<String>();
    let fragment = Html::parse_fragment(&decoded);
    let mut lines = Vec::new();
    for p in fragment.root_element().child_elements() {
        if p.value().name() != "p"
            || p.descendants()
                .skip(1)
                .filter_map(ElementRef::wrap)
                .any(|e| e.value().name() != "strong" || e.value().attrs().next().is_some())
            || p.attr("style").is_some_and(|s| s != "text-align:justify")
            || p.attr("class").is_some()
            || hidden_control(p)
            || access_marker(p)
        {
            return None;
        }
        lines.push(normalize(&p.text().collect::<String>()));
    }
    (lines.len() > 1 && lines[0].starts_with(description)).then(|| lines.join("\n\n"))
}

// Repeated layouts can contain a nested story or a link to a separate report.
pub(super) fn foreign_report(n: ElementRef, url: &str) -> bool {
    n.attr("data-post-url").is_some_and(|v| v != url)
        || n.value().name() == "article"
        || named(n, "article-detail")
        || matches!(n.attr("role"), Some("article" | "comment"))
        || n.attr("itemtype").is_some_and(|types| {
            types
                .split_ascii_whitespace()
                .any(|t| t.ends_with("Article"))
        })
        || n.value().name() == "a"
            && n.attr("rel").is_some_and(|v| {
                v.split_ascii_whitespace()
                    .any(|r| r.eq_ignore_ascii_case("bookmark"))
            })
}

// Plain text cannot preserve a deletion or the scale of a raised digit.
pub(super) fn ambiguous_inline(n: ElementRef) -> bool {
    matches!(n.value().name(), "del" | "s" | "strike")
        || matches!(n.value().name(), "sup" | "sub")
            && n.text().any(|t| t.contains(char::is_numeric))
        || n.attr("style")
            .is_some_and(|s| s.to_ascii_lowercase().contains("line-through"))
}

// Flattening adjacent text nodes must not invent a different number.
pub(super) fn joined_digits(n: ElementRef) -> bool {
    let mut digit = false;
    n.text().filter(|t| !t.is_empty()).any(|t| {
        let joined = digit && t.starts_with(char::is_numeric);
        digit = t.ends_with(char::is_numeric);
        joined
    })
}

fn anchored_sections(
    heading: ElementRef,
    article: &Article,
    displayed: &str,
    page: &layout_recovery::Page,
) -> Option<String> {
    let empty = &HashSet::new();
    let story = heading
        .ancestors()
        .filter_map(ElementRef::wrap)
        .find(|e| e.value().name() == "article" || named(*e, "article-detail"))?;
    let mut bodies = story
        .descendants()
        .filter_map(ElementRef::wrap)
        .filter(|e| named(*e, "article-body"));
    let body = bodies.next()?;
    if bodies.next().is_some() {
        return None;
    }
    let alternate = displayed != article.title;
    let disputed = |n: ElementRef| {
        owner_layout::disputed_report(n, page.url)
            || ambiguous_inline(n)
            || n != story && foreign_report(n, page.url)
    };
    if alternate {
        // The same public story must explicitly pair both titles and the
        // visible introduction. Metadata never supplies the recovered prose.
        let mut leads = story
            .descendent_elements()
            .filter(|n| named(*n, "article-lead"));
        let lead = leads.next()?;
        if leads.next().is_some()
            || story.attr("data-post-url").is_some_and(|v| v != page.url)
            || heading
                .ancestors()
                .chain(heading.descendants())
                .chain(lead.ancestors())
                .chain(lead.descendants())
                .filter_map(ElementRef::wrap)
                .any(|n| disputed(n) || n.value().name() == "a")
            || !embedded::confirms_titles(
                page,
                displayed,
                &article.title,
                &visible_heading(lead, empty),
            )
        {
            return None;
        }
    }
    let visible = |p: ElementRef| {
        std::iter::once(p)
            .chain(p.ancestors().filter_map(ElementRef::wrap))
            .all(public_element)
    };
    let link = |n: ElementRef| n.value().name() == "a" && n.attr("href").is_some();
    let mut lines = Vec::new();
    for p in body.descendent_elements() {
        // A recommendation can put its linked heading outside the prose wrapper.
        if alternate && owner_layout::linked_heading(p) && visible(p) {
            return None;
        }
        if !matches!(p.value().name(), "p" | "h2" | "h3")
            || !p
                .ancestors()
                .filter_map(ElementRef::wrap)
                .take_while(|e| *e != body)
                .any(|e| named(e, "text-paragraph"))
            || !visible(p)
        {
            continue;
        }
        if alternate
            && (p
                .ancestors()
                .filter_map(ElementRef::wrap)
                .any(|n| link(n) || disputed(n))
                || p.descendent_elements().any(disputed)
                || joined_digits(p))
        {
            return None;
        }
        let line = visible_heading(p, empty);
        // An inline citation can be useful, but a linked headline followed
        // by punctuation is still a link to another report.
        if alternate
            && p.descendent_elements().any(link)
            && filtered_text(p, link).len() * 2 < line.len()
        {
            return None;
        }
        if !line.is_empty() {
            lines.push(line);
        }
    }
    if lines.len() < 3 {
        return None;
    }
    let text = lines.join("\n\n");

    let (before, after) = text.split_once(&article.text)?;
    (!article.text.is_empty()
        && text.len() > article.text.len()
        && (before.is_empty() || before.ends_with("\n\n"))
        && (after.is_empty() || after.starts_with("\n\n")))
    .then_some(text)
}

// An affiliate URL list, a notification prompt or a succession of clipped
// teasers may score better than prose. Replace only with a unique story
// corroborated by publisher metadata and visible editorial markup.
fn displaced(
    root: ElementRef,
    article: &Article,
    title: &str,
    description: &str,
) -> Option<String> {
    let empty = HashSet::new();
    let visible = |e: ElementRef| {
        std::iter::once(e)
            .chain(e.ancestors().filter_map(ElementRef::wrap))
            .all(|a| {
                // A legacy ad container can surround the entire #story page.
                let wrapper = a.value().name() == "div"
                    && a.attr("id") == Some("zedo_ad_content")
                    && a.attr("class") == Some("new_article_width")
                    && a.attr("style").is_none()
                    && a.child_elements().any(|c| c.attr("id") == Some("story"));
                (wrapper || !hidden(a, true, &empty, false, false))
                    && !access_marker(a)
                    && !hidden_control(a)
            })
    };
    let elements = || root.descendants().filter_map(ElementRef::wrap);
    let text = |e| visible_heading(e, &empty);
    let urls =
        article.text.starts_with("https://") && article.text.matches("https://").nth(2).is_some();
    let prompt = article.text.starts_with("Get notified") && article.text.len() < 180;
    let cards = article
        .text
        .lines()
        .filter(|s| s.ends_with("..."))
        .nth(2)
        .is_some();
    if !urls && !prompt && !cards {
        return None;
    }
    let mut matches = elements().filter(|e| {
        if urls {
            e.attr("id") == Some("ck-content")
        } else if prompt {
            named(*e, "ds-article-content-desc")
        } else {
            e.value().name() == "p"
                && e.parent()
                    .and_then(ElementRef::wrap)
                    .is_some_and(|a| named(a, "markdown"))
                && e.child_elements()
                    .filter(|a| a.value().name() == "br")
                    .nth(3)
                    .is_some()
        }
    });
    let body = matches.next()?;
    if matches.next().is_some() || !visible(body) {
        return None;
    }
    if cards && !urls && !prompt {
        let lead = description.trim_end_matches('.');
        lead.chars().nth(39)?;
        // A place name in a link can split the opening sentence. Only a
        // line break separates paragraphs, including in unspaced scripts.
        let mut prose = String::new();
        for child in body.children() {
            if let Some(text) = child.value().as_text() {
                prose.push_str(text);
            } else if let Some(e) = ElementRef::wrap(child) {
                match e.value().name() {
                    "br" => prose.push('\0'),
                    "a" if e.attr("href").is_some()
                        && e.child_elements().next().is_none()
                        && visible(e) =>
                    {
                        prose.extend(e.text());
                    }
                    _ => return None,
                }
            }
        }
        let lines = prose
            .split('\0')
            .map(normalize)
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>();
        return (lines.len() >= 3 && lines[0].starts_with(lead)).then(|| lines.join("\n\n"));
    }
    let headline = &article.title;
    if headline.is_empty()
        || !title.starts_with(headline)
        || !elements().any(|e| {
            matches!(e.value().name(), "h1" | "h2" | "h3") && visible(e) && text(e) == *headline
        })
    {
        return None;
    }
    let lines = body
        .child_elements()
        .filter(|e| visible(*e))
        .filter_map(|e| match e.value().name() {
            "p" | "h2" | "h3" => Some(text(e)),
            "figure" => e
                .child_elements()
                .find(|a| a.value().name() == "figcaption" && visible(*a))
                .map(text),
            _ => None,
        })
        .filter(|l| !l.is_empty() && !l.starts_with("Disclaimer:"))
        .collect::<Vec<_>>();
    let corroborated = if urls {
        elements().any(|e| e.value().name() == "h4" && visible(e) && text(e) == description)
    } else {
        description.chars().nth(39).is_some()
            && lines.iter().any(|s| {
                s.replace('\'', "")
                    .starts_with(&description.replace('\'', ""))
            })
    };
    (corroborated && lines.len() >= 2 && lines.iter().map(String::len).sum::<usize>() > 400)
        .then(|| lines.join("\n\n"))
}

pub(super) fn title_only(section: ElementRef) -> bool {
    let mut children = section.child_elements();
    children
        .next()
        .is_some_and(|h| heading_tag(h.value().name()) && named(h, "page_title"))
        && children.next().is_none()
        && section
            .children()
            .filter_map(|n| n.value().as_text())
            .all(|t| t.trim().is_empty())
}

pub(super) fn trailing_gallery(heading: ElementRef, title: Option<&str>) -> bool {
    heading
        .next_siblings()
        .filter_map(ElementRef::wrap)
        .take_while(|p| p.value().name() == "p")
        .skip(2)
        .any(|p| {
            !hidden_control(p)
                && !access_marker(p)
                && p.child_elements().nth(1).is_some()
                && p.child_elements().all(|image| {
                    image.value().name() == "img"
                        && image.attr("alt") == title
                        && title.is_some()
                        && !hidden_control(image)
                })
        })
}

// An author biography can win the prose score on a video story whose
// actual report uses line breaks. Require an exact biography match and
// bind the alternative to the same visible heading and page.
pub(super) fn report_before_bio(
    doc: &Html,
    url: &str,
    article: &Article,
) -> Option<(String, Option<String>)> {
    let root = doc.root_element();
    let title = embedded::unique_meta(root, url, "og:title")?;
    if title != article.title || title.is_empty() || embedded::conflicting_url(root, url) {
        return None;
    }
    let mut heads = root
        .descendent_elements()
        .filter(|n| n.value().name() == "h1");
    let head = heads.next()?;
    let owner = head.parent().and_then(ElementRef::wrap)?;
    let public = |e: ElementRef| {
        !conflicts(e, url) && !noneditorial_detail(e) && !id_or_class(e).any(|s| NOISE.is_match(s))
    };
    if heads.next().is_some()
        || visible_heading(head, &HashSet::new()) != title
        || head
            .descendent_elements()
            .chain(head.ancestors().filter_map(ElementRef::wrap))
            .any(|e| !public(e))
        || !head
            .ancestors()
            .filter_map(ElementRef::wrap)
            .any(|e| matches!(e.value().name(), "main" | "article"))
    {
        return None;
    }
    let mut date = None;
    let mut copy = None;
    let mut bio = None;
    for node in root.descendent_elements() {
        if embedded::structured_script(node) {
            if date.is_some()
                || !public(node.parent().and_then(ElementRef::wrap)?)
                || conflicts(node, url)
            {
                return None;
            }
            let raw = node.text().next().filter(|s| s.len() <= 262144)?;
            let data: serde_json::Value = serde_json::from_str(raw).ok()?;
            let media = &data["mainEntityOfPage"];
            if data["@type"] != "WebPage"
                || data["url"] != url
                || data["headline"] != title
                || media["@type"] != "VideoObject"
                || media["name"] != title
                || [&data, media].into_iter().any(|part| {
                    embedded::disputed_state(part)
                        || !part["articleBody"].is_null()
                        || ["canonicalUrl", "url"]
                            .iter()
                            .any(|k| part.get(*k).is_some_and(|v| v != url))
                })
            {
                return None;
            }
            let raw = data["datePublished"].as_str()?.to_owned();
            date = Some(date::resolve("", &[raw])?);
        }
        if node.value().name() == "meta"
            && [node.attr("name"), node.attr("property")].contains(&Some("twitter:title"))
            && node.attr("content") != Some(title)
        {
            return None;
        }
        if node.value().name() == "div"
            && (node.attr("data-element") == Some("page-description-body")
                || has_itemprop(node, "description"))
            && (copy.replace(node).is_some() || node.parent() != Some(*owner) || !public(node))
        {
            return None;
        }
        if node.value().name() == "p"
            && ["author-bio-text", "author__bio-text", "author-biography"]
                .iter()
                .any(|key| named(node, key))
        {
            let profile = normalize(&node.text().collect::<String>());
            if profile.is_empty() || !article.text.ends_with(&profile) {
                continue;
            }
            let parent = node.parent().and_then(ElementRef::wrap)?;
            if bio.replace(profile).is_some()
                || copy.is_none()
                || !named(parent, "author-bio")
                || !node.ancestors().any(|p| p.id() == owner.id())
                || node
                    .descendent_elements()
                    .chain(
                        node.ancestors()
                            .filter_map(ElementRef::wrap)
                            .take_while(|p| *p != owner),
                    )
                    .any(|e| !public(e) || e.value().name() == "article")
            {
                return None;
            }
        }
    }
    let prefix = article.text.strip_suffix(&bio?)?;
    let copy = copy?;
    // A video template can contain a summary of an unrelated clip. Bind
    // it to the active page object before displacing the selected prose.
    if (date.is_none() && open_graph(root, "og:video:type").is_some())
        || !head.next_siblings().any(|v| v.id() == copy.id())
        || head
            .next_siblings()
            .take_while(|v| v.id() != copy.id())
            .filter_map(ElementRef::wrap)
            .any(|n| heading_tag(n.value().name()) || n.attr("role") == Some("heading"))
    {
        return None;
    }
    let mut paragraphs = Vec::new();
    let mut separated = true;
    for n in copy.children() {
        if let Some(e) = ElementRef::wrap(n) {
            if e.value().name() != "br" || !public(e) {
                return None;
            }
            separated = true;
        } else if let Some(t) = n.value().as_text() {
            let line = normalize(t);
            if line.is_empty() {
                continue;
            }
            if !separated
                || paragraphs.len() >= 16
                || line.chars().nth(39).is_none()
                || line.ends_with("...")
                || line.ends_with('…')
                || line.to_ascii_lowercase().starts_with("subscribe ")
                || paragraphs.contains(&line)
            {
                return None;
            }
            paragraphs.push(line);
            separated = false;
        }
    }
    if paragraphs.len() < 2 {
        return None;
    }
    // Some templates continue the description in ordinary paragraphs.
    // Only take adjacent plain text before the divider or the byline.
    for node in copy
        .next_siblings()
        .filter_map(ElementRef::wrap)
        .take_while(|n| n.value().name() == "p")
    {
        if paragraphs.len() >= 16
            || !public(node)
            || node.child_elements().next().is_some()
            || hidden(node, true, &HashSet::new(), false, false)
        {
            return None;
        }
        let line = normalize(&node.text().collect::<String>());
        if line.chars().nth(39).is_none()
            || line.ends_with('…')
            || line.ends_with("...")
            || paragraphs.contains(&line)
        {
            return None;
        }
        paragraphs.push(line);
    }
    let body = paragraphs.join("\n\n");
    // A selection can already contain the report plus a writer profile.
    // Preserve the selection if it contains anything else.
    if !prefix.is_empty() && (!prefix.ends_with("\n\n") || normalize(prefix) != normalize(&body)) {
        return None;
    }
    Some((body, date))
}

fn story_path(url: &url::Url) -> &str {
    url.path().strip_suffix('/').unwrap_or(url.path())
}

pub(super) fn conflicts(node: ElementRef, url: &str) -> bool {
    node.attr("data-article-id").is_some() || conflicting_context(node, url)
}

pub(super) fn conflicting_context(node: ElementRef, url: &str) -> bool {
    hidden_control(node)
        || blocked_panel(node)
        || restricted_region(node)
        || node.attr("data-restricted").is_some()
        || matches!(
            node.attr("role"),
            Some("complementary" | "navigation" | "dialog" | "menu" | "link")
        )
        || embedded::conflicting_labels(node, url)
}

// Relative fragments and empty links are not evidence of ownership.
fn linked_destination(request: &url::Url, link: ElementRef) -> Option<url::Url> {
    let href = link.attr("href")?.trim();
    if !href.starts_with('/') && !href.starts_with("https://") && !href.starts_with("http://") {
        return None;
    }
    let to = request.join(href).ok()?;
    (to.origin() == request.origin() && to.username().is_empty() && to.password().is_none())
        .then_some(to)
}

// A completed tab can contain several full reports, each introduced by a
// permalink. Only change the winning column when it links to a different
// story and the requested column has its own corroborated opening.
pub(super) fn streamed_post(
    rows: &[Passage],
    page: &layout_recovery::Page,
    winner: NodeId,
    completed: &HashSet<&str>,
) -> Option<NodeId> {
    let url = page.url;
    if completed.is_empty() || url.is_empty() {
        return None;
    }
    let column = page.doc.tree.get(winner).and_then(ElementRef::wrap)?;
    let other = column.prev_siblings().find_map(ElementRef::wrap)?;
    let panel = column
        .ancestors()
        .filter_map(ElementRef::wrap)
        .find(|e| e.attr("role") == Some("tabpanel"))?;
    if panel.attr("data-state") != Some("active")
        || !panel
            .ancestors()
            .filter_map(ElementRef::wrap)
            .any(|n| n.attr("id").is_some_and(|id| completed.contains(id)))
        || !heading_tag(other.value().name())
    {
        return None;
    }
    let root = page.doc.root_element();
    let request = url::Url::parse(url).ok()?;
    let link = |h: ElementRef| {
        let mut children = h.child_elements();
        let a = children.next().filter(|a| a.value().name() == "a")?;
        if children.next().is_some() || a.attr("rel").is_some() || a.attr("download").is_some() {
            return None;
        }
        linked_destination(&request, a)
    };
    // A linked heading can introduce a correction within this same report.
    // A contradictory ownership declaration rules out moving the selection.
    if column
        .descendants()
        .chain(other.descendants())
        .filter_map(ElementRef::wrap)
        .chain(
            column
                .ancestors()
                .filter_map(ElementRef::wrap)
                .take_while(|n| *n != panel),
        )
        .any(|e| {
            [
                "itemid",
                "data-story-url",
                "data-article-url",
                "data-page-url",
                "data-url",
            ]
            .iter()
            .any(|k| {
                e.attr(k).is_some_and(|v| {
                    request.join(v).is_ok_and(|s| {
                        s.origin() == request.origin() && story_path(&s) == story_path(&request)
                    })
                })
            })
        })
    {
        return None;
    }
    let peer = link(other)?;
    let peer_name = visible_heading(other, completed);
    if !matches!(request.scheme(), "http" | "https")
        || request.query().is_some()
        || request.fragment().is_some()
        || peer.query().is_some()
        || peer.fragment().is_some()
        || story_path(&peer) == story_path(&request)
        || story_path(&peer).rsplit_once('/')?.0 != story_path(&request).rsplit_once('/')?.0
        || peer_name.is_empty()
        || !links_elsewhere(root, other, &peer_name, url)
    {
        return None;
    }
    let mut matches = panel
        .descendent_elements()
        .filter(|e| heading_tag(e.value().name()) && link(*e).as_ref() == Some(&request));
    let heading = matches.next()?;
    let body = next_element(heading)?;
    let name = visible_heading(heading, completed);
    name.chars().nth(11)?;
    if matches.next().is_some()
        || heading.value().name() != other.value().name()
        || body.value().name() != column.value().name()
        || name != visible_heading(heading.child_elements().next()?, completed)
        || name == peer_name
        || root.descendent_elements().any(|n| {
            n.value().name() == "title"
                && !page.matches_heading(&name, &visible_heading(n, completed))
        })
        || !page.agrees("og:type", true, |s| s == "article")
        || !page.agrees("og:url", true, |s| s == url)
        || !page.agrees("og:title", true, |s| page.matches_heading(&name, s))
        || !page.permits_recovery()
    {
        return None;
    }
    let blocked = |n: ElementRef| {
        if n.attr("id").is_some_and(|id| completed.contains(id)) {
            return n
                .value()
                .attrs()
                .any(|(k, _)| !matches!(k, "id" | "hidden"));
        }
        owner_layout::disputed_report(n, url)
            || n.attr("role") == Some("tabpanel") && n != panel
            || matches!(n.value().name(), "article" | "h1")
            || article_body(n)
    };
    if heading
        .ancestors()
        .chain(heading.descendants())
        .chain(body.descendants())
        .chain(other.descendants())
        .filter_map(ElementRef::wrap)
        .any(blocked)
        || body.descendent_elements().any(owner_layout::linked_heading)
    {
        return None;
    }
    let mut prose = rows.iter().filter(|p| {
        p.groups.first() == Some(&body.id())
            && p.score > 0
            && p.paragraph
            && p.unlinked
            && p.text.chars().nth(39).is_some()
            && !p.text.ends_with('…')
            && !p.text.ends_with("...")
    });
    let lead = prose.next()?;
    let second = prose.find(|p| p.text != lead.text)?;
    let intro = embedded::unique_meta(root, url, "og:description")?;
    intro.chars().nth(59)?;
    if body.child_elements().next()?.id() != lead.id
        || !lead.text.starts_with(intro)
        || rows.iter().any(|p| {
            p.groups.first() != Some(&body.id())
                && (p.text.contains(intro) || p.text.contains(&second.text))
        })
    {
        return None;
    }
    let embedded::ArticleRecord::Single(record) = embedded::matching_report(page.doc, &name, url)
    else {
        return None;
    };
    record
        .is_none_or(|t| t.contains(&lead.text) && t.contains(&second.text))
        .then_some(body.id())
}

// A permalink can serve the site's front page. Confirm the mismatch
// independently in both the canonical URL and the Open Graph metadata.
fn homepage_request(root: ElementRef, url: &str, title: &str) -> Option<url::Url> {
    let head = root.child_elements().find(|e| e.value().name() == "head")?;
    let meta = |key| embedded::unique_meta(head, url, key);
    if meta("og:type")? != "website" || meta("og:site_name")? != title || meta("og:title")? != title
    {
        return None;
    }
    let home = url::Url::parse(meta("og:url")?).ok()?;
    let request = url::Url::parse(url).ok()?;
    let mut canonical = head
        .child_elements()
        .filter(|e| e.value().name() == "link" && e.attr("rel") == Some("canonical"));
    (home.path() == "/"
        && home.query().is_none()
        && home.fragment().is_none()
        && !story_path(&request).is_empty()
        && request.join(canonical.next()?.attr("href")?).ok()? == home
        && canonical.next().is_none())
    .then_some(request)
}

// A slide caption can outscore all the links. Require the entire result
// to be the label of a card for another story and preserve actual prose.
pub(super) fn homepage_card(doc: &Html, url: &str, article: &Article) -> bool {
    let body = article.text.as_str();
    if body.is_empty() || body.contains('\n') || url.is_empty() || article.title.is_empty() {
        return false;
    }
    let root = doc.root_element();
    let title = article.title.as_str();
    let Some(request) = homepage_request(root, url, title) else {
        return false;
    };
    let mut masthead = false;
    let mut card = false;
    let mut headlines = HashSet::new();
    for e in root.descendent_elements() {
        let tag = e.value().name();
        if matches!(tag, "article" | "base") || article_body(e) || named(e, "article-body") {
            return false;
        }
        match tag {
            "h1" | "title" => {
                if normalize(&e.text().collect::<String>()) != title {
                    return false;
                }
                masthead |= tag == "h1";
            }
            "p" if normalize(&e.text().collect::<String>()).contains(body) => return false,
            "h2" | "h3" if headlines.len() < 2 => {
                if let Some(href) = e
                    .child_elements()
                    .find(|n| n.value().name() == "a")
                    .and_then(|a| a.attr("href"))
                {
                    headlines.insert(href);
                }
            }
            "a" if std::iter::once(e).chain(e.child_elements()).any(|n| {
                (n.attr("title") == Some(body) || n.attr("alt") == Some(body)) && !hidden_control(n)
            }) =>
            {
                if std::iter::once(e)
                    .chain(e.ancestors().filter_map(ElementRef::wrap))
                    .any(|n| {
                        matches!(n.value().name(), "template" | "noscript") || hidden_control(n)
                    })
                {
                    continue;
                }
                let Some(to) = linked_destination(&request, e) else {
                    return false;
                };
                if story_path(&to).is_empty()
                    || story_path(&to).rsplit('/').next() == story_path(&request).rsplit('/').next()
                {
                    return false;
                }
                card = true;
            }
            _ => {}
        }
    }
    card && masthead && headlines.len() >= 2
}

// Some permalinks serve a section template. Confirm the selected text
// belongs to a different, visibly linked story before replacing it.
fn identifies_other_story(
    root: ElementRef,
    request: &url::Url,
    heading: ElementRef,
    title: &str,
    selected: &str,
) -> bool {
    let empty = HashSet::new();
    let mut found = None;
    let mut names = Vec::new();
    let already_selected = selected.contains("\n\n");
    for e in root.descendent_elements() {
        if has_itemprop(e, "articleBody") || embedded::structured_script(e) {
            return false;
        }
        if matches!(e.value().name(), "title" | "h1") {
            names.push(visible_heading(e, &empty));
        }
        match e.value().name() {
            "base" if e.attr("href").is_some() => return false,
            "meta" => {
                for key in ["property", "name"].iter().filter_map(|k| e.attr(k)) {
                    let expected = match key.to_ascii_lowercase().as_str() {
                        "og:title" | "twitter:title" | "title" => title,
                        "og:url" => request.as_str(),
                        "og:description" | "twitter:description" | "description"
                            if e.attr("content").is_some_and(|s| s.trim() == selected) =>
                        {
                            return false
                        }
                        _ => continue,
                    };
                    if e.attr("content").map(str::trim) != Some(expected) {
                        return false;
                    }
                }
            }
            tag if e != heading && (tag == "h1" || heading_tag(tag)) => {
                let mut links = e.descendent_elements().filter(|a| a.value().name() == "a");
                let Some(link) = links.next() else { continue };
                if links.next().is_some() {
                    return false;
                }
                let Some(to) = linked_destination(request, link) else {
                    continue;
                };
                if story_path(&to) == story_path(request) {
                    return false;
                }
                let Some(line) = next_element(e) else {
                    continue;
                };
                if !matches!(line.value().name(), "p" | "span")
                    || !already_selected && visible_heading(line, &empty) != selected
                {
                    continue;
                }
                let label = visible_heading(link, &empty);
                let path = story_path(&to);
                let requested = story_path(request);
                if found.is_some()
                    || label.is_empty()
                    || label == title
                    || label != visible_heading(e, &empty)
                    || to.fragment().is_some()
                    || requested
                        .strip_prefix(path)
                        .is_some_and(|s| s.starts_with('/'))
                    || path
                        .strip_prefix(requested)
                        .is_some_and(|s| s.starts_with('/'))
                    || link
                        .descendent_elements()
                        .chain(line.descendent_elements())
                        .any(|n| conflicts(n, to.as_str()) || hidden(n, true, &empty, false, false))
                    || !e
                        .ancestors()
                        .filter_map(ElementRef::wrap)
                        .any(|a| a.value().name() == "article")
                    || std::iter::once(e)
                        .chain(e.ancestors().filter_map(ElementRef::wrap))
                        .any(|n| hidden(n, true, &empty, false, false) || conflicts(n, to.as_str()))
                {
                    return false;
                }
                found = Some(label);
            }
            _ => {}
        }
    }
    found.is_some_and(|other| !names.iter().any(|name| name.contains(&other)))
}

pub(super) fn linked_report(
    doc: &Html,
    url: &str,
    article: &Article,
) -> Option<(String, String, Option<String>)> {
    let root = doc.root_element();
    let story = root
        .descendent_elements()
        .find(|e| e.value().name() == "article")?;
    let header = story
        .child_elements()
        .next()
        .filter(|e| e.value().name() == "header")?;
    let heading = header.child_elements().next()?;
    let anchor = heading
        .child_elements()
        .next()
        .filter(|e| e.value().name() == "a")?;
    let request = url::Url::parse(url).ok()?;
    let to = linked_destination(&request, anchor)?;
    if !matches!(request.scheme(), "http" | "https")
        || !request.username().is_empty()
        || request.password().is_some()
        || request.path() == "/"
        || request.fragment().is_some()
        || to.fragment().is_some()
        || story_path(&to) != story_path(&request)
        || to.query() != request.query()
        || !(heading_tag(heading.value().name()) || heading.value().name() == "h1")
        || embedded::conflicting_url(root, url)
    {
        return None;
    }
    let empty = HashSet::new();
    let blocked = |e: ElementRef| {
        conflicts(e, url)
            || hidden(e, true, &empty, false, false)
            || noneditorial_detail(e)
            || e.value().name() == "a"
    };
    let headline = visible_heading(anchor, &empty);
    if headline.chars().nth(11).is_none()
        || visible_heading(heading, &empty) != headline
        || conflicts(anchor, url)
        || anchor.ancestors().filter_map(ElementRef::wrap).any(blocked)
        || anchor.descendent_elements().skip(1).any(blocked)
        || !identifies_other_story(root, &request, heading, &headline, &article.text)
    {
        return None;
    }

    // Only copy direct prose or an opening quote. Nested stories, missing
    // paragraphs, and two versions of one report are all ambiguous.
    let mut lines = Vec::new();
    let mut stamp = None;
    for node in story.descendent_elements().skip(1) {
        let parent = node.parent().and_then(ElementRef::wrap)?;
        let direct = parent == story
            || (parent.value().name() == "blockquote" && parent.parent() == Some(*story));
        match node.value().name() {
            "article" => return None,
            "div" | "section" | "span" | "strong"
                if direct && !visible_heading(node, &empty).is_empty() =>
            {
                return None
            }
            "p" => {
                let line = visible_heading(node, &empty);
                if line.is_empty() {
                    continue;
                }
                if !direct
                    || blocked(parent)
                    || node.descendent_elements().any(blocked)
                    || line.contains("...")
                    || line.contains('…')
                    || line.to_lowercase().contains("noticia completa")
                    || (!article.text.contains("\n\n")
                        && (article.text.contains(&line) || line.contains(&article.text)))
                {
                    return None;
                }
                lines.push(line);
            }
            "footer"
                if direct
                    && node.child_elements().next().is_none()
                    && !blocked(parent)
                    && !conflicts(node, url)
                    && node.value().attrs().all(|(key, value)| {
                        key == "style" || (key == "class" && value == "published")
                    }) =>
            {
                if let Some(date) = date::spanish_stamp(&visible_heading(node, &empty)) {
                    if stamp.replace(date).is_some() {
                        return None;
                    }
                }
            }
            tag if (tag == "h1" || heading_tag(tag)) && node != heading => return None,
            _ => {}
        }
    }
    let body = lines.join("\n\n");
    if article.text.contains('\n') && article.text != body {
        return None;
    }
    body.chars().nth(59)?;
    let name = title_key(&headline);
    let report = title_key(&body);
    if !name
        .split_whitespace()
        .any(|word| word.chars().nth(4).is_some() && report.contains(word))
    {
        return None;
    }
    Some((headline, body, stamp))
}

// A permalink to a feed entry can pin its report above a much longer,
// unrelated story. Require agreement between URL, metadata and visible post.
pub(super) fn pinned(doc: &Html, html: &str, url: &str, title: &str) -> Option<String> {
    let root = doc.root_element();
    let elements = || root.descendants().filter_map(ElementRef::wrap);
    let mut canonical =
        elements().filter(|e| e.value().name() == "link" && e.attr("rel") == Some("canonical"));
    if title.is_empty()
        || open_graph(root, "og:title")? != title
        || canonical.next()?.attr("href")? != url
        || canonical.next().is_some()
    {
        return None;
    }
    let mut pins = elements().filter(|e| named(*e, "sticky-post"));
    let pin = pins.next()?;
    if pins.next().is_some() {
        return None;
    }
    let mut posts = pin
        .child_elements()
        .filter(|e| e.value().name() == "article");
    let post = posts.next()?;
    if posts.next().is_some() || recovery_locked(doc, html) || embedded_restricted(doc, html) {
        return None;
    }
    let nodes = || post.descendants().filter_map(ElementRef::wrap);
    let empty = HashSet::new();
    let blocked = |e: ElementRef| {
        hidden(e, true, &empty, false, false) || access_marker(e) || hidden_control(e)
    };
    let mut heads = nodes().filter(|e| matches!(e.value().name(), "h1" | "h2"));
    let head = heads.next()?;
    let mut bodies = nodes().filter(|e| named(*e, "markup"));
    let body = bodies.next()?;
    if heads.next().is_some()
        || bodies.next().is_some()
        || visible_heading(head, &empty) != title
        || [head, body].into_iter().any(|e| {
            std::iter::once(e)
                .chain(e.ancestors().filter_map(ElementRef::wrap))
                .any(blocked)
        })
    {
        return None;
    }
    let lines: Vec<_> = body
        .child_elements()
        .filter(|p| {
            p.value().name() == "p"
                && !blocked(*p)
                && !p.descendants().filter_map(ElementRef::wrap).any(blocked)
        })
        .map(|p| visible_heading(p, &empty))
        .filter(|line| !line.is_empty())
        .collect();
    (lines.len() >= 2).then(|| lines.join("\n\n"))
}

// The answer's aria-hidden state is expected until its control opens it.
// Access and advertising exclusions apply to both sides of the binding.
fn blocked_panel(e: ElementRef) -> bool {
    named(e, "hidden")
        || named(e, "d-none")
        || named(e, "paid-content")
        || named(e, "ad")
        || named(e, "related")
        || named(e, "advertisement")
        || access_marker(e)
        || sponsored_element(e)
        || [
            "data-sponsored",
            "data-premium",
            "data-paid",
            "data-paywall",
            "data-paywall-wrapper",
            "data-ad-slot",
        ]
        .iter()
        .any(|k| e.attr(k).is_some())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn prefer_corroborated_prose_over_unrelated_selections() {
        let title = "Quarterly profits rose ten percent";
        let lead = "The company made a larger profit than last year after expanding capacity.";
        let prose = "The annual report included the revised projections for June. ".repeat(8);
        for (winner,body) in [
 ("https://a.test\nhttps://b.test\nhttps://c.test",format!("<h4>{lead}</h4><div id='ck-content'><p>Report</p><p>{prose}</p></div>")),
 ("Get notified of the latest headlines!",format!("<div class='new_article_width' id='zedo_ad_content'><div id='story'><div class='ds-article-content-desc'><p>{lead}</p><p>{prose}</p></div></div></div>")),
 ("One...\nTwo...\nThree...",format!("<div class='markdown'><p>{lead}<br><br>Report<br><br>{prose}</p></div>"))
 ]{
 let mut article=parse("", "en");
 article.title=title.into();
 article.text=winner.into();
 let markup=format!("<meta property='og:title' content='{title}'><meta property='og:description' content='{lead}'><h1>{title}</h1><div>{body}</div>");
 let recover_page=|s:&str|recover(&Html::parse_document(s),s,"",&article,&markers::Markers::scan(s));
 assert!(recover_page(&markup).unwrap().contains("revised projections"));
 assert!(recover_page(&markup.replace("</h1><div>", "</h1><div hidden>")).is_none());
 assert!(recover_page(&markup.replace(&format!("content='{lead}'"), "content='Other news'")).is_none());
 }
    }
}
