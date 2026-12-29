use super::{
    access_marker, hidden, hidden_control, id_or_class, named, normalize, open_graph, ElementRef,
    HashSet, Html, RESTRICTED,
};

// Detached public lines must include no alternative owner or access signal.
// The document itself can be labelled "story premium" while the headline
// remains public. Never extend that exception to an article or its children.
fn contested(n: ElementRef, url: &str) -> bool {
    let page = n.value().name() == "body"
        && named(n, "story")
        && named(n, "premium")
        && n.value()
            .attrs()
            .all(|(k, _)| matches!(k, "class" | "tpl" | "itemscope" | "itemtype"));
    n.attr("data-article-id").is_some()
        || super::embedded::conflicting_attributes(n, url)
        || id_or_class(n).any(|s| super::NOISE.is_match(s))
        || hidden(n, true, &HashSet::new(), false, false)
        || if page {
            n.value()
                .classes()
                .any(|c| c != "premium" && (RESTRICTED.is_match(c) || super::ACCESS.is_match(c)))
        } else {
            super::unrelated_detail(n) || super::restricted_region(n)
        }
}

fn distinct_detail(line: &str, selected: &str) -> bool {
    let core = line.trim_end_matches(|c: char| {
        c.is_whitespace() || c.is_ascii_punctuation() || matches!(c, '。' | '…')
    });
    let lower = line.to_ascii_lowercase();
    core.chars().nth(49).is_some()
        && !selected.contains(core)
        && !super::interstitial(line)
        && !(lower.starts_with("subscribe to ")
            || lower.starts_with("get ") && lower.contains("subscription"))
}

// A separate headline or article boundary ends the current story. A
// newsletter form can have its own heading between the title and the body.
fn consecutive(root: ElementRef, from: ElementRef, to: ElementRef) -> bool {
    let owner = |e: ElementRef| {
        e.ancestors()
            .filter_map(ElementRef::wrap)
            .find(|a| matches!(a.value().name(), "article" | "main" | "body"))
            .map(|n| n.id())
    };
    if owner(from) != owner(to) {
        return false;
    }
    for n in root
        .descendent_elements()
        .skip_while(|n| *n != from)
        .skip(1)
    {
        if n == to {
            return true;
        }
        if n.value().name() == "article"
            || named(n, "story-divider")
            || named(n, "related")
            || n.attr("data-article-id").is_some()
            || n.attr("itemid").is_some()
            || (super::heading_tag(n.value().name()) || n.attr("role") == Some("heading"))
                && !n
                    .ancestors()
                    .filter_map(ElementRef::wrap)
                    .any(|e| e.value().name() == "form")
        {
            return false;
        }
    }
    false
}

fn column_layout(c: &str) -> bool {
    matches!(
        c,
        "vertical-ad-con"
            | "horizontal-ad-con"
            | "vertical-ad-container"
            | "horizontal-ad-container"
    )
}

// An owned grid is handled by ad_column below. Generic extraction cannot
// check the headline, publication metadata and article boundaries together.
pub(super) fn column_grid(e: ElementRef) -> bool {
    e.value().classes().any(column_layout)
        && named(e, "container")
        && e.descendent_elements().any(|n| named(n, "article-body"))
        && e.ancestors()
            .filter_map(ElementRef::wrap)
            .last()
            .is_some_and(|root| {
                open_graph(root, "og:title").is_some()
                    && open_graph(root, "og:description").is_some()
                    || super::embedded::disputed_publication(root, "")
            })
}

// Some page grids name the entire layout for the ad column. Collect only
// the public paragraphs directly inside the verified story.
pub(super) fn ad_column(doc: &Html, url: &str, article: &super::Article) -> Option<String> {
    use super::embedded;
    let root = doc.root_element();
    let title = embedded::unique_meta(root, url, "og:title")?;
    let description =
        embedded::unique_meta(root, url, "og:description")?.trim_end_matches(['.', '…', ' ']);
    if description.chars().nth(59).is_none()
        || title.is_empty()
        || title != article.title
        || !url.is_empty() && embedded::conflicting_url(root, url)
    {
        return None;
    }
    let mut bodies = root
        .descendent_elements()
        .filter(|e| named(*e, "article-body"));
    let body = bodies.next()?;
    if bodies.next().is_some() || body.value().name() != "div" {
        return None;
    }
    let grid = body.ancestors().filter_map(ElementRef::wrap).find(|e| {
        e.value().name() == "div"
            && named(*e, "container")
            && e.value().classes().any(column_layout)
            && e.parent()
                .and_then(ElementRef::wrap)
                .is_some_and(|n| n.value().name() == "main")
    })?;
    let mut headings = root
        .descendent_elements()
        .filter(|n| n.value().name() == "h1");
    let heading = headings.next()?;
    if headings.next().is_some()
        || !heading.ancestors().any(|n| n.id() == grid.id())
        || super::visible_heading(heading, &HashSet::new()) != title
        || !consecutive(root, heading, body)
        || embedded::disputed_publication(root, url)
    {
        return None;
    }
    for e in [body, heading] {
        if e.ancestors()
            .filter_map(ElementRef::wrap)
            .chain([e])
            .any(|n| {
                if n == grid {
                    super::unrelated_detail(n)
                        || embedded::conflicting_region(n, url)
                        || n.attr("data-article-id").is_some()
                        || n.attr("id").is_some_and(|id| super::NOISE.is_match(id))
                        || n.value()
                            .classes()
                            .any(|c| c != "container" && !column_layout(c))
                } else {
                    contested(n, url)
                }
            })
        {
            return None;
        }
    }
    let mut paragraphs = Vec::new();
    for p in body.child_elements() {
        if super::heading_tag(p.value().name()) || p.value().name() == "article" {
            break;
        }
        if p.value().name() != "p"
            || p.descendent_elements().any(|n| {
                contested(n, url)
                    || n != p && !matches!(n.value().name(), "strong" | "b" | "span" | "i" | "em")
            })
        {
            continue;
        }
        let line = normalize(&p.text().collect::<String>());
        if !line.is_empty() && !super::interstitial(&line) {
            paragraphs.push(line);
        }
    }
    (paragraphs.first()?.starts_with(description)
        && paragraphs
            .iter()
            .filter(|s| s.chars().nth(59).is_some())
            .nth(2)
            .is_some())
    .then(|| paragraphs.join("\n\n"))
}

// When a page splits the headline and the public body across articles,
// confirm both visible blocks independently. Never take text from JSON.
pub(super) fn paired_intro(doc: &Html, url: &str, selected: &str) -> Option<String> {
    use super::{embedded, owner_layout};
    fn path(n: ElementRef<'_>) -> impl Iterator<Item = ElementRef<'_>> {
        std::iter::once(n).chain(n.ancestors().filter_map(ElementRef::wrap))
    }
    let root = doc.root_element();
    let elements = |tag| {
        root.descendent_elements()
            .filter(move |n| n.value().name() == tag)
    };
    let mut articles = elements("article");
    let intro = articles.next()?;
    let body = articles.next()?;
    let mut headings = elements("h1");
    let h = headings.next()?;
    let mut lines = intro
        .descendent_elements()
        .filter(|n| n.value().name() == "p");
    let p = lines.next()?;
    let main = elements("main").next()?;
    let first = selected.split("\n\n").next()?;
    let anchor = body
        .child_elements()
        .find(|n| n.text().any(|s| !s.trim().is_empty()))?;
    let text = normalize(&p.text().collect::<String>());
    if articles.next().is_some()
        || headings.next().is_some()
        || lines.next().is_some()
        || !consecutive(intro, h, p)
        || !path(intro).any(|n| n == main)
        || !path(body).any(|n| n == main)
        || path(body).any(|n| n == intro)
        || !matches!(anchor.value().name(), "p" | "div")
        || [p, h, anchor]
            .iter()
            .any(|n| n.child_elements().next().is_some())
        || first.chars().nth(49).is_none()
        || normalize(&anchor.text().collect::<String>()) != first
        || !distinct_detail(&text, selected)
        || text.contains(first)
        || embedded::unique_meta(root, url, "og:description")? != text
        || embedded::unique_meta(root, url, "og:url")? != url
        || embedded::conflicting_url(root, url)
        || elements("script")
            .filter(|n| embedded::structured_script(*n))
            .nth(1)
            .is_some()
    {
        return None;
    }
    let site = url::Url::parse(url).ok()?.origin().ascii_serialization();
    let closed = closed_parts(h, url, |item| {
        let mut state = item.clone();
        let Some(fields) = state.as_object_mut() else {
            return false;
        };
        fields.remove("hasPart");
        fields.remove("isAccessibleForFree");
        item["description"] == text
            && item.get("canonicalUrl").is_none_or(|v| v == url)
            && item.get("@id").is_none_or(|v| {
                v.as_str().is_some_and(|id| {
                    id.split('#').next() == Some(url) || id.starts_with(&format!("{site}/#"))
                })
            })
            && item["articleBody"]
                .as_str()
                .and_then(|body| body.strip_prefix(first))
                .is_some_and(|tail| tail.is_empty() || tail.starts_with(char::is_whitespace))
            && !embedded::disputed_state(&state)
    })?;
    if !body.descendent_elements().any(&closed) {
        return None;
    }
    // Only the title is used for identity. Its styling can label the
    // subscription without enclosing either of the two public paragraphs.
    if path(h).take_while(|n| *n != intro).any(|n| {
        closed(n)
            || super::unrelated_detail(n)
            || embedded::conflicting_attributes(n, url)
            || n.attr("data-visible")
                .is_some_and(|v| !matches!(v, "true" | "1"))
            || hidden(n, true, &HashSet::new(), false, false)
    }) {
        return None;
    }
    for n in path(p).chain(path(anchor)) {
        if closed(n)
            || owner_layout::disputed_report(n, url)
            || inactive_control(n)
            || ["role", "itemtype", "data-post-url"]
                .iter()
                .any(|k| n.attr(k).is_some())
            || id_or_class(n)
                .flat_map(|s| s.split([' ', '-', '_']))
                .any(|word| matches!(word, "hidden" | "card" | "feed" | "none" | "ad" | "widget"))
        {
            return None;
        }
        // The share label alone can describe an inert layout container.
        let layout = n != anchor
            && matches!(n.value().name(), "section" | "div")
            && n.value().attrs().all(|(key, _)| key == "class")
            && n.attr("class").is_some_and(|c| {
                c.split(['-', '_']).any(|w| w == "share")
                    && c.split("share").all(|s| !super::NOISE.is_match(s))
            });
        if !layout && contested(n, url) {
            return None;
        }
    }
    Some(format!("{text}\n\n{selected}"))
}

// A public subheading may be separated from the first paragraph by several
// columns. Require both the page identity and a selected, visible preview.
// Never follow the teaser into the restricted sibling.
pub(super) fn named_deck(
    doc: &Html,
    url: &str,
    article: &super::Article,
) -> Option<(String, String)> {
    use super::{embedded, has_itemprop, next_element, owner_layout};
    let root = doc.root_element();
    let canonical = embedded::unique_meta(root, url, "og:url")?;
    let social = embedded::unique_meta(root, url, "og:title")?;
    let headline = normalize(social);
    if url.is_empty()
        || headline.is_empty()
        || canonical.trim_end_matches('/') != url.trim_end_matches('/')
        || embedded::conflicting_url(root, canonical)
    {
        return None;
    }
    let mut headings = root
        .descendent_elements()
        .filter(|n| n.value().name() == "h1");
    let title = headings.next()?;
    let sub = next_element(title)?;
    if headings.next().is_some()
        || !has_itemprop(title, "name")
        || owner_layout::linked_heading(title)
        || normalize(&title.text().collect::<String>()) != headline
        || sub.value().name() != "h2"
        || !has_itemprop(sub, "name")
        || sub.child_elements().next().is_some()
    {
        return None;
    }
    let mut anchors = root
        .descendent_elements()
        .filter(|n| n.attr("id") == Some("first-element"));
    let anchor = anchors.next()?;
    if anchors.next().is_some()
        || anchor.value().name() != "p"
        || !anchor
            .next_siblings()
            .filter_map(ElementRef::wrap)
            .take(2)
            .any(|n| named(n, "paywall"))
    {
        return None;
    }
    if !consecutive(root, sub, anchor) {
        return None;
    }
    let opening = normalize(&anchor.text().collect::<String>());
    opening.chars().nth(39)?;
    let deck = normalize(&sub.text().collect::<String>());
    if sub.attr("role") == Some("complementary") && article.text == format!("{deck}\n\n{opening}") {
        return (normalize(&article.title) == headline).then(|| (article.title.clone(), opening));
    }
    for e in [title, sub, anchor] {
        if e.ancestors()
            .filter_map(ElementRef::wrap)
            .chain([e])
            .any(|n| {
                contested(n, url)
                    || n.value().name() != "body" && owner_layout::uncertain_source(n, url)
                    || ["data-story-url", "data-article-url"]
                        .into_iter()
                        .any(|key| n.attr(key).is_some_and(|v| v != url))
            })
        {
            return None;
        }
    }
    // Resolve a spacing-induced search title only here, after both the
    // visible heading and the selected opening confirm this exact story.
    let selected = if normalize(&article.title) == headline {
        article.title.clone()
    } else if social != headline
        && embedded::unique_meta(root, url, "og:type")? == "article"
        && embedded::unique_meta(root, url, "og:description")? == opening
        && article.text.split("\n\n").take(2).any(|p| p == opening)
    {
        headline
    } else {
        return None;
    };
    if article.text == deck
        && anchor.child_elements().next().is_none()
        && distinct_detail(&opening, &deck)
        && !opening.contains(&deck)
    {
        return Some((selected, format!("{deck}\n\n{opening}")));
    }
    (deck.chars().count() <= 500
        && article.text.split("\n\n").any(|p| p == opening)
        && distinct_detail(&deck, &article.text)
        && !deck.contains(&opening)
        && deck != selected)
        .then(|| (selected, format!("{deck}\n\n{}", article.text)))
}

// Match two consecutive selected paragraphs before inserting an opening
// from the same story. Neither the article headline nor the published deck
// can by itself identify the report in a second, unrelated column.
pub(super) fn markdown(doc: &Html, url: &str, article: &super::Article) -> Option<String> {
    use super::{article_body, next_element};
    let root = doc.root_element();
    let mut editors = root.descendent_elements().filter(|n| named(*n, "markdown"));
    let editor = editors.next()?;
    if editors.next().is_some()
        || super::embedded::unique_meta(root, url, "og:title")?
            .split(" | ")
            .next()?
            != article.title
        || !url.is_empty() && super::embedded::conflicting_url(root, url)
        || root.descendent_elements().any(|n| {
            n.value().name() == "meta"
                && n.attr("name") == Some("og:url")
                && n.attr("content") != Some(url)
        })
        || super::embedded::disputed_publication(root, url)
    {
        return None;
    }
    let mut paragraphs = editor.child_elements();
    let first = paragraphs.next().filter(|n| n.value().name() == "p")?;
    let second = paragraphs.next().filter(|n| n.value().name() == "p")?;
    let parent = editor.parent().and_then(ElementRef::wrap)?;
    let wrapper = if parent.value().name() == "div" && parent.child_elements().nth(1).is_none() {
        parent
    } else {
        editor
    };
    let region = wrapper.parent().and_then(ElementRef::wrap)?;
    let owner = region.parent().and_then(ElementRef::wrap)?;
    let lead = region.child_elements().next()?;
    let relative = std::cell::LazyCell::new(|| {
        if root
            .descendent_elements()
            .any(|n| n.value().name() == "base")
        {
            return None;
        }
        let base = url::Url::parse(url).ok()?;
        Some(base[url::Position::BeforePath..].to_owned())
    });
    if owner.value().name() != "article"
        || owner
            .descendent_elements()
            .filter(|n| n.value().name() == "h1")
            .count()
            != 1
        || !owner.child_elements().any(|n| {
            n.value().name() == "h1" && super::visible_heading(n, &HashSet::new()) == article.title
        })
        || owner.ancestors().filter_map(ElementRef::wrap).any(|n| {
            let target = n
                .attr("data-url")
                .filter(|p| {
                    p.starts_with('/') && !p.starts_with("//") && relative.as_deref() == Some(*p)
                })
                .unwrap_or(url);
            super::unrelated_detail(n) || super::embedded::conflicting_region(n, target)
        })
        || !(article_body(region)
            || region
                .value()
                .classes()
                .any(|s| s == "article-body" || s.ends_with("-article-body")))
        || lead.value().name() != "p"
        || next_element(lead)? != wrapper
        || lead
            .descendants()
            .chain(first.descendants())
            .chain(second.descendants())
            .chain(first.ancestors().take_while(|n| n.id() != owner.id()))
            .chain([*owner])
            .filter_map(ElementRef::wrap)
            .any(|n| contested(n, url))
        || lead
            .descendent_elements()
            .filter(|n| *n != lead)
            .any(|n| !matches!(n.value().name(), "strong" | "span" | "b" | "em" | "i"))
    {
        return None;
    }
    let plain = |n: ElementRef| normalize(&n.text().collect::<String>());
    let full = plain(lead);
    // A bold standfirst can be repeated verbatim as a complete paragraph.
    // Keep a distinct continuation when only that first sentence repeats.
    let value = lead
        .child_elements()
        .next()
        .filter(|n| matches!(n.value().name(), "b" | "strong"))
        .map(plain)
        .filter(|s| s.ends_with(['.', '?', '!', '。']) && article.text.lines().any(|p| p == s))
        .and_then(|s| full.strip_prefix(&s))
        .map(str::trim_start)
        .unwrap_or(&full);
    let head = plain(first);
    let tail = plain(second);
    if !distinct_detail(value, &article.text)
        || normalize(&article.text).contains(value)
        || value.contains(&head) && value.contains(&tail)
        || head.chars().nth(39).is_none()
        || tail.chars().nth(39).is_none()
    {
        return None;
    }
    let pair = format!("{head}\n\n{tail}");
    let mut anchors = article.text.match_indices(&pair);
    let (offset, _) = anchors.next()?;
    if anchors.next().is_some() || (offset != 0 && !article.text[..offset].ends_with("\n\n")) {
        return None;
    }
    let mut result = article.text.clone();
    result.insert_str(offset, &format!("{value}\n\n"));
    Some(result)
}

// Only replace an empty result or text entirely accounted for by the offer.
fn contains_lines(panel: ElementRef, selected: &str) -> bool {
    // Inline emphasis may split punctuation from a word, and buttons
    // between selected lines may have been omitted by the main extractor.
    let text: String = panel.text().flat_map(str::split_whitespace).collect();
    selected
        .lines()
        .all(|line| text.contains(&line.split_whitespace().collect::<String>()))
}

pub(super) fn recover(doc: &Html, selected: &str) -> Option<String> {
    let root = doc.root_element();
    let description = open_graph(root, "og:description").map(normalize);
    let segments = HashSet::new();
    let mut leads = root
        .descendants()
        .filter_map(ElementRef::wrap)
        .filter_map(|e| {
            let prefix = e
                .value()
                .classes()
                .find_map(|c| c.strip_suffix("-paywall-preview"));
            let summary = selected.is_empty() && named(e, "summary") && description.is_some();
            if !summary && prefix.is_none() {
                return None;
            }
            let mut children = e.child_elements();
            let p = children.next()?;
            if p.value().name() != "p"
                || children.next().is_some()
                || p.child_elements().next().is_some()
            {
                return None;
            }
            let lead = normalize(&p.text().collect::<String>());
            if lead.chars().count() < 50
                || p.ancestors()
                    .filter_map(ElementRef::wrap)
                    .chain([p])
                    .any(|a| {
                        hidden_control(a)
                            || access_marker(a)
                            // The article can declare a paid body and still
                            // expose a distinct preview before its offer. Only
                            // the preview can use this paired layout below.
                            || (hidden(a, true, &segments, false, false)
                                && !(prefix.is_some()
                                    && e.parent() == Some(*a)
                                    && a.value().name() == "article"
                                    && a.attr("data-paid") == Some("true")
                                    && a.value().attrs().all(|(k, _)| matches!(k, "class" | "id" | "data-paid"))
                                    && !id_or_class(a).any(|s| super::NOISE.is_match(s)))
                                && !(summary
                                    && a.value().name() == "div"
                                    && named(a, "head-and-caption")
                                    && a.attr("style").is_none()
                                    && a.value().classes().all(|c| {
                                        c == "head-and-caption" || c.ends_with("-detail")
                                    })
                                    && a.descendants()
                                        .filter_map(ElementRef::wrap)
                                        .any(|h| h.value().name() == "h1")))
                            || id_or_class(a).any(|v| {
                                v.split_ascii_whitespace().any(|token| {
                                    RESTRICTED.is_match(token)
                                        && !(a == e
                                            && token
                                                .strip_suffix("-paywall-preview")
                                                .is_some_and(|s| !RESTRICTED.is_match(s)))
                                })
                            })
                    })
            {
                return None;
            }
            if let Some(prefix) = prefix {
                let story = e.parent().and_then(ElementRef::wrap)?;
                if story.value().name() != "article" || story.attr("data-paid") != Some("true") {
                    return None;
                }
                let offer = format!("{prefix}-paywall-wrap");
                e.next_siblings().filter_map(ElementRef::wrap).find(|a| {
                    named(*a, &offer)
                        && contains_lines(*a, selected.strip_prefix(&lead).unwrap_or(selected))
                })?;
            } else if description.as_deref() != Some(&lead) {
                return None;
            }
            Some(lead)
        });
    let lead = leads.next()?;
    leads.next().is_none().then_some(lead)
}

// A disclosure card beside a locked article is not a successful extraction.
pub(super) fn disclosure_only(doc: &Html, selected: &str) -> bool {
    let elements = || {
        doc.root_element()
            .descendants()
            .filter_map(ElementRef::wrap)
    };
    let mut declarations = elements()
        .filter(|e| e.value().name() == "meta" && e.attr("itemprop") == Some("isAccessibleForFree"))
        .peekable();
    if declarations.peek().is_none() || !declarations.all(super::explicit_denial) {
        return false;
    }
    elements().any(|e| {
        e.value().name() == "h4"
            && e.attr("id")
                .is_some_and(|id| id.starts_with("disclosure-title"))
            && e.parent().and_then(ElementRef::wrap).is_some_and(|panel| {
                panel.value().name() == "div"
                    && panel.child_elements().next() == Some(e)
                    && !panel
                        .ancestors()
                        .chain(panel.descendants())
                        .filter_map(ElementRef::wrap)
                        .any(|a| a.value().name() == "article" || super::article_body(a))
                    && panel
                        .descendants()
                        .filter_map(ElementRef::wrap)
                        .any(|a| a.value().name() == "a" && a.attr("href").is_some())
                    && contains_lines(panel, selected)
            })
    })
}

// The selected story can start or end one block too soon. Extend only at
// matching paragraph boundaries, never from an unanchored nearby section.
pub(super) fn restore_sections(doc: &Html, selected: &str) -> Option<String> {
    use super::{next_element, unrelated_detail, NOISE};
    let first = selected.lines().next()?;
    let last = selected.lines().next_back()?;
    let public = |e: ElementRef| {
        e.ancestors()
            .filter_map(ElementRef::wrap)
            .chain([e])
            .all(|n| {
                !unrelated_detail(n)
                    && !id_or_class(n).any(|v| NOISE.is_match(v) || RESTRICTED.is_match(v))
            })
    };
    let plain = |e: ElementRef| normalize(&e.text().collect::<String>());
    let ordinal = |line: &str| {
        line.split_whitespace().next().and_then(|part| match part {
            "1" | "１" => Some(1),
            "2" | "２" => Some(2),
            _ => None,
        })
    };
    // Several captions may share the same header. Inspect its lead and
    // image once, even if none of those captions are usable.
    let mut headers = std::collections::HashMap::new();
    let mut additions = doc.root_element().descendent_elements().filter_map(|e| {
        let (at, addition) = match e.value().name() {
            "div" if named(e, "article-details-text") && last.len() >= 50 => {
                let next = next_element(e)?;
                if next.value().name() != "div"
                    || next.attr("class") != e.attr("class")
                    || !e
                        .ancestors()
                        .filter_map(ElementRef::wrap)
                        .any(|n| n.value().name() == "article")
                    || e.child_elements().next().is_some()
                    || !public(e)
                    || plain(e) != last
                {
                    return None;
                }
                (selected.len(), next)
            }
            "p" if named(e, "paragraph-indent") => {
                let section = e.parent().and_then(ElementRef::wrap)?;
                let next = next_element(section)?;
                let title = section.child_elements().next()?;
                let heading = next.child_elements().next()?;
                if section.value().name() != "section"
                    || next.value().name() != "section"
                    || title.value().name() != "h2"
                    || heading.value().name() != "h2"
                    || next_element(title) != Some(e)
                    || next_element(e).is_some()
                    || ordinal(&plain(title)) != Some(1)
                    || !public(title)
                    || ordinal(first) != Some(2)
                    || !public(heading)
                    || plain(heading) != first
                {
                    return None;
                }
                let p = next_element(heading)?;
                let opening = plain(p).split_whitespace().collect::<String>();
                let anchor = selected
                    .strip_prefix(first)?
                    .split_whitespace()
                    .flat_map(str::chars);
                if p.value().name() != "p"
                    || !public(p)
                    || opening.chars().count() < 20
                    || !anchor.take(opening.chars().count()).eq(opening.chars())
                {
                    return None;
                }
                (0, e)
            }
            "figcaption" if e.attr("itemprop") == Some("caption") && first.len() >= 50 => {
                let wrapper = e.parent().and_then(ElementRef::wrap)?;
                let head = wrapper.parent().and_then(ElementRef::wrap)?;
                if !named(wrapper, "caption")
                    || !named(head, "hasCaption")
                    || !*headers.entry(head.id()).or_insert_with(|| {
                        head.child_elements()
                            .any(|n| n.value().name() == "p" && plain(n) == first && public(n))
                            && head
                                .descendent_elements()
                                .any(|n| n.value().name() == "img")
                    })
                {
                    return None;
                }
                (first.len(), e)
            }
            _ => return None,
        };
        if addition.child_elements().next().is_some() || !public(addition) {
            return None;
        }
        let s = plain(addition);
        if s.chars().count() < 50 || selected.contains(&s) {
            return None;
        }
        Some((at, s))
    });
    let (at, text) = additions.next()?;
    if additions.next().is_some() {
        return None;
    }
    let (a, b) = selected.split_at(at);
    Some(
        [a.trim_end(), &text, b.trim_start()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("\n\n"),
    )
}

// A subscription prompt can follow a visible opening inside a branded page.
// Stay in the opening's single column. Never reparse the whole paid layout.
pub(super) fn branded_lead(doc: &Html, url: &str) -> Option<String> {
    use super::embedded;
    let root = doc.root_element();
    let mut headings = root
        .descendent_elements()
        .filter(|n| n.value().name() == "h1");
    let heading = headings.next()?;
    let title = embedded::unique_meta(root, url, "og:title")?;
    let mut bodies = root.descendent_elements().filter(|n| {
        n.value()
            .classes()
            .any(|c| c.ends_with("body--access-wall"))
    });
    let body = bodies.next()?;
    let mut column = body.child_elements().next()?;
    let wall = super::next_element(column)?;
    let blocked = |e| {
        super::unrelated_detail(e)
            || embedded::conflicting_region(e, url)
            || hidden(e, true, &HashSet::new(), false, true)
    };
    if headings.next().is_some()
        || bodies.next().is_some()
        || embedded::unique_meta(root, url, "og:type")? != "article"
        || title.trim().is_empty()
        || super::visible_heading(heading, &HashSet::new()) != title
        || !body.ancestors().filter_map(ElementRef::wrap).any(|a| {
            a.value()
                .classes()
                .any(|name| super::BRANDING.is_match(name))
                && heading.ancestors().any(|h| h.id() == a.id())
        })
        || !body
            .parent()
            .and_then(ElementRef::wrap)
            .is_some_and(|n| n.value().name() == "main")
        || !wall
            .descendent_elements()
            .any(|n| n.value().classes().any(|c| c.ends_with("--paywall")))
        || [body, heading].into_iter().any(|e| {
            e.ancestors()
                .filter_map(ElementRef::wrap)
                .chain([e])
                .any(blocked)
        })
        || embedded::disputed_publication(root, url)
    {
        return None;
    }
    loop {
        if column.value().name() != "div" || contested(column, url) {
            return None;
        }
        let mut children = column.child_elements();
        let child = children.next()?;
        if children.next().is_some() {
            break;
        }
        column = child;
    }
    let paragraphs: Vec<_> = column
        .child_elements()
        .filter(|n| n.value().name() == "p" && !n.descendent_elements().any(|e| contested(e, url)))
        .map(|n| normalize(&n.text().collect::<String>()))
        .filter(|s| !s.is_empty())
        .collect();
    paragraphs
        .iter()
        .filter(|p| p.chars().nth(79).is_some())
        .nth(1)
        .map(|_| paragraphs.join("\n\n"))
}

// A timestamped wire brief can be one bare line. A shortened headline
// identifies the dispatch, while the description confirms the complete line.
// Feed links may quote the same line or another, longer story.
pub(super) fn dispatch(doc: &Html, url: &str, title: &str) -> Option<String> {
    use super::embedded;
    let root = doc.root_element();
    let prefix = title.trim_end_matches(['.', '…']).trim_end();
    let description = embedded::unique_meta(root, url, "description")?.trim();
    if prefix.chars().nth(7).is_none()
        || description.strip_prefix(prefix)?.chars().nth(7).is_none()
        || !description.ends_with(super::SENTENCE_ENDS)
        || description.ends_with("...")
        || embedded::conflicting_url(root, url)
    {
        return None;
    }
    let mut found = None;
    let mut titles = 0;
    let mut published = None;
    for node in root.descendent_elements() {
        match node.value().name() {
            "script" if embedded::structured_script(node) => return None,
            "title" => {
                if !node.text().next()?.trim().starts_with(title) || hidden_control(node) {
                    return None;
                }
                titles += 1;
            }
            "h1" if node.text().collect::<String>().trim() != title => return None,
            "meta" => {
                for key in [node.attr("name"), node.attr("property")]
                    .into_iter()
                    .flatten()
                {
                    let expected = match key.to_ascii_lowercase().as_str() {
                        "description" if hidden_control(node) => return None,
                        "visibility" | "access" if super::denied_access(node.attr("content")?) => {
                            return None
                        }
                        "article:published_time" => {
                            published = Some(super::date::resolve(
                                "",
                                &[node.attr("content")?.to_owned()],
                            )?);
                            continue;
                        }
                        "og:description" | "twitter:description" => description,
                        "og:title" | "twitter:title" => title,
                        "og:type" => "article",
                        "og:url" | "twitter:url" => url,
                        _ => continue,
                    };
                    if node.attr("content").map(str::trim) != Some(expected) {
                        return None;
                    }
                }
            }
            "div"
                if node.child_elements().next().is_none()
                    && node.text().map(str::trim).eq([description]) =>
            {
                if std::iter::once(node)
                    .chain(node.ancestors().filter_map(ElementRef::wrap))
                    .any(|n| contested(n, url) || inactive(n))
                {
                    continue;
                }
                if found.replace(node).is_some() {
                    return None;
                }
            }
            _ => (),
        }
    }
    if titles != 1 {
        return None;
    }
    let line = found?;
    // The date belongs to this line only within the same group. A link,
    // new heading or related story starts another group.
    let local = |e: ElementRef| {
        matches!(e.value().name(), "div" | "span" | "time")
            && !inactive(e)
            && !super::unrelated_detail(e)
            && !embedded::conflicting_region(e, url)
            && e.attr("data-article-id").is_none()
    };
    let mut dates = line
        .next_siblings()
        .take(16)
        .filter_map(ElementRef::wrap)
        .take_while(|e| matches!(e.value().name(), "div" | "span" | "time") && !inactive(*e))
        .filter(|e| local(*e))
        .flat_map(|e| std::iter::once(e).chain(e.child_elements().take(8)))
        .filter_map(|e| {
            if !local(e)
                || e.child_elements().next().is_some()
                || e.text().nth(1).is_some()
                || !(e.value().name() == "time" || named(e, "date"))
            {
                return None;
            }
            let stamp = e.text().next()?.trim();
            if !stamp.contains(':') || stamp.len() > 32 {
                return None;
            }
            super::date::resolve("", &[stamp.to_owned()])
        });
    let date = dates.next()?;
    (dates.next().is_none() && published.is_none_or(|s| s == date)).then(|| description.to_owned())
}

fn inactive(n: ElementRef) -> bool {
    id_or_class(n).any(|v| {
        v.split([' ', '-', '_'])
            .any(|word| matches!(word, "card" | "feed" | "menu" | "share" | "subscribe"))
    }) || inactive_control(n)
}

fn inactive_control(n: ElementRef) -> bool {
    control_except_permalink(n, None)
}

fn control_except_permalink(n: ElementRef, permalink: Option<&str>) -> bool {
    n.value().attrs().any(|(key, value)| match key {
        "href" | "onclick" | "data-href" | "data-target-url" => true,
        "data-link" => Some(value) != permalink,
        "contenteditable" => value != "false",
        "role" => value.split_ascii_whitespace().any(|word| {
            matches!(
                word.to_ascii_lowercase().as_str(),
                "link" | "button" | "navigation" | "feed"
            )
        }),
        "data-deleted" => !matches!(value, "false" | "0"),
        "data-visibility" => {
            super::denied_access(value) || value.trim().eq_ignore_ascii_case("hidden")
        }
        _ => false,
    })
}

// Strip only the selected lines attributable to a subscription panel.
// A genuine public paragraph may precede an explicitly restricted section.
pub(super) fn subscription_notice(doc: &Html, url: &str, selected: &mut String) {
    let root = doc.root_element();
    for n in root.descendent_elements() {
        if named(n, "paywall-content-fallback")
            && (hidden_control(n) || named(n, "hidden"))
            && n.ancestors()
                .filter_map(ElementRef::wrap)
                .any(|a| named(a, "paywall"))
            && contains_lines(n, selected)
        {
            *selected = public_lead(root, url).unwrap_or_default();
            return;
        }
        if !named(n, "summary_fader") {
            continue;
        }
        let Some(summary) = n.parent().and_then(ElementRef::wrap) else {
            continue;
        };
        if super::article_declaration(summary, |item| {
            let part = &item["hasPart"];
            item["isAccessibleForFree"] == false
                && part["isAccessibleForFree"] == false
                && part["cssSelector"]
                    .as_str()
                    .and_then(|s| s.strip_prefix('.'))
                    .is_some_and(|c| named(summary, c))
        }) == Some(true)
        {
            let offer = super::next_element(summary)
                .filter(|n| n.attr("id").is_some_and(|id| id.ends_with("sign_up")));
            // Index complete lines once. The same fact can appear in the
            // public lead and again in a longer continuation or sales pitch.
            let mut notices = HashSet::new();
            for panel in std::iter::once(summary).chain(offer) {
                notices.extend(panel.text().map(normalize));
                for p in panel
                    .descendent_elements()
                    .filter(|p| p.value().name() == "p")
                {
                    notices.insert(normalize(&p.text().collect::<String>()));
                }
            }
            let mut public = summary
                .prev_siblings()
                .find_map(ElementRef::wrap)
                .filter(|p| p.value().name() == "p" && !contested(*p, url))
                .map(|p| normalize(&p.text().collect::<String>()));
            *selected = selected
                .split("\n\n")
                .filter(|line| {
                    !notices.contains(*line)
                        || public.take_if(|lead| lead.as_str() == *line).is_some()
                })
                .collect::<Vec<_>>()
                .join("\n\n");
            return;
        }
    }
}

// A subscription menu may win the text scoring. Only displace it if the
// selection starts at its heading and every line belongs to this one panel.
fn offer_only(column: ElementRef, selected: &str) -> bool {
    let Some(first) = selected.lines().next() else {
        return false;
    };
    column.descendent_elements().any(|panel| {
        panel.attr("data-nosnippet").is_some()
            && panel
                .value()
                .classes()
                .any(|c| c == "paywall" || c.ends_with("-paywall"))
            && !panel.descendent_elements().any(|n| {
                super::article_body(n)
                    || n.value().name() == "article"
                    || named(n, "no-paywall")
                    || named(n, "non-paywall")
            })
            && panel
                .descendent_elements()
                .find(|e| super::heading_tag(e.value().name()))
                .is_some_and(|h| normalize(&h.text().collect::<String>()) == first)
            && panel
                .descendent_elements()
                .filter(|n| n.value().name() == "a" && n.attr("href").is_some())
                .nth(1)
                .is_some()
            && contains_lines(panel, selected)
    })
}

fn read_parts(
    regions: &[serde_json::Value],
    parts: &mut std::collections::HashMap<String, bool>,
) -> bool {
    // Do not evaluate arbitrary CSS or guess at missing/conflicting parts.
    regions.iter().all(|part| {
        let Some(selectors) = part["cssSelector"].as_str() else {
            return false;
        };
        let Some(free) = part["isAccessibleForFree"].as_bool() else {
            return false;
        };
        part["@type"] == "WebPageElement"
            && part.as_object().is_some_and(|p| p.len() == 3)
            && selectors.split(',').all(|selector| {
                selector.trim().strip_prefix('.').is_some_and(|class| {
                    !class.is_empty()
                        && class
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
                        && parts.insert(class.to_owned(), free).is_none()
                })
            })
    })
}

fn closed_parts(
    heading: ElementRef,
    url: &str,
    confirms: impl Fn(&serde_json::Value) -> bool,
) -> Option<impl Fn(ElementRef) -> bool> {
    let title = super::visible_heading(heading, &HashSet::new());
    let mut parts = std::collections::HashMap::new();
    let valid = super::article_declaration(heading, |item| {
        let page = &item["mainEntityOfPage"];
        let part = &item["hasPart"];
        let regions = part
            .as_array()
            .map_or(std::slice::from_ref(part), Vec::as_slice);
        item["isAccessibleForFree"] == false
            && !title.is_empty()
            && item["headline"]
                .as_str()
                .is_some_and(|v| normalize(v) == title)
            && (page == url || page["@id"] == url)
            && page.get("url").is_none_or(|u| u == url)
            && item.get("url").is_none_or(|v| v == url)
            && read_parts(regions, &mut parts)
            && confirms(item)
    });
    // Mixed declarations have their own public-preview path below.
    if valid != Some(true) || parts.is_empty() || parts.values().any(|free| *free) {
        return None;
    }

    if parts.keys().any(|k| {
        let k = k.strip_prefix('-').unwrap_or(k);
        !k.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_' || c == '-')
    }) {
        return None;
    }
    Some(move |n: ElementRef| n.value().classes().any(|class| parts.contains_key(class)))
}

// A clipped subscriber section can outscore the public introduction.
// Keep the document intact for dates, access checks and public previews.
// Restrict scoring to whole, unaffected blocks from this story.
pub(super) fn excluded_blocks(doc: &Html, url: &str) -> Option<HashSet<super::NodeId>> {
    use super::{owner_layout, Edge};
    let root = doc.root_element();
    let mut headings = root
        .descendent_elements()
        .filter(|n| n.value().name() == "h1");
    let heading = headings.next()?;
    let story = heading
        .ancestors()
        .filter_map(ElementRef::wrap)
        .find(|n| n.value().name() == "article")?;
    if headings.next().is_some()
        || super::embedded::conflicting_url_with_alias(root, url, |u| u == url)
    {
        return None;
    }
    let closed = closed_parts(heading, url, |_| true)?;
    let request = url::Url::parse(url).ok()?;
    let other_page = |n: ElementRef| {
        ["data-story-url", "data-article-url", "data-post-url"]
            .iter()
            .filter_map(|k| n.attr(k))
            .any(|s| {
                request.join(s).is_ok_and(|mut owner| {
                    owner.set_fragment(None);
                    owner != request
                })
            })
    };
    // Stock boards with their own captions often sit beside a restricted
    // report. Keep tables within the story and any separate article body.
    let detached_table = |n: ElementRef| {
        n.value().name() == "table"
            && n.child_elements().any(|e| e.value().name() == "caption")
            && !n
                .ancestors()
                .filter_map(ElementRef::wrap)
                .any(|a| a.value().name() == "article" || super::has_itemprop(a, "articleBody"))
    };
    // A headline can live in a different article node from its public body.
    // Exclude the declared sections themselves, never everything outside
    // the headline's container. A local CMS id alone says nothing about the URL.
    let mut excluded = HashSet::new();
    let mut has_closed_text = false;
    let mut skip = None;
    for edge in root.traverse() {
        match edge {
            Edge::Open(node) => {
                let Some(n) = ElementRef::wrap(node) else {
                    continue;
                };
                if skip.is_none() {
                    let separate = n != story
                        && n.value().name() == "article"
                        && owner_layout::article_conflict(n, url);
                    if closed(n) {
                        if !n.text().any(|v| !v.trim().is_empty()) {
                            continue;
                        }
                        has_closed_text = true;
                        // Never splice around a hidden negative or separator.
                        // Invalidate the enclosing passage as a whole.
                        for parent in n.ancestors() {
                            if !excluded.insert(parent.id()) {
                                break;
                            }
                        }
                    } else if !separate
                        && !owner_layout::comment_markup(n)
                        && !other_page(n)
                        && !detached_table(n)
                    {
                        continue;
                    }
                    skip = Some(n.id());
                }
                excluded.insert(n.id());
            }
            Edge::Close(n) if Some(n.id()) == skip => skip = None,
            _ => {}
        }
    }
    has_closed_text.then_some(excluded)
}

// Some subscription articles declare both the public preview and the paid
// continuation in NewsArticle.hasPart. Only use visible paragraphs from
// explicitly free regions of the same story. Never read a body from JSON.
pub(super) fn declared_parts(doc: &Html, url: &str, title: &str, selected: &str) -> Option<String> {
    use super::{embedded, title_key};
    let root = doc.root_element();
    let mut headings = root
        .descendent_elements()
        .filter(|n| n.value().name() == "h1");
    let heading = headings.next()?;
    let column = heading
        .ancestors()
        .filter_map(ElementRef::wrap)
        .find(|n| n.value().name() == "article")?;
    let segments = HashSet::new();
    let key = title_key(title);
    let address = embedded::permalink(url, open_graph(root, "og:url"));
    if url.is_empty()
        || key.is_empty()
        || headings.next().is_some()
        || (!selected.is_empty() && !offer_only(column, selected))
        || embedded::conflicting_url_with_alias(root, address, |link| link == url)
        || root
            .descendent_elements()
            .any(|n| n.value().name() == "meta" && access_marker(n))
        || title_key(&super::visible_heading(heading, &segments)) != key
    {
        return None;
    }
    let mut parts = std::collections::HashMap::new();
    let valid = super::article_declaration(heading, |item| {
        if item["isAccessibleForFree"] != false
            || item["mainEntityOfPage"]["@id"] != address
            || item.get("url").is_some_and(|v| v != address)
            || !item["headline"]
                .as_str()
                .is_some_and(|h| title_key(&normalize(h)) == key)
        {
            return false;
        }
        let Some(regions) = item["hasPart"].as_array() else {
            return false;
        };
        let mut publication = item.clone();
        let Some(fields) = publication.as_object_mut() else {
            return false;
        };
        fields.remove("isAccessibleForFree");
        fields.remove("hasPart");
        if embedded::disputed_state(&publication) {
            return false;
        }
        read_parts(regions, &mut parts)
    });
    if valid != Some(true) || !parts.values().any(|free| !free) || !parts.values().any(|free| *free)
    {
        return None;
    }
    // A self-link on the headline can repeat the canonical path.
    let page = url::Url::parse(address).ok();
    let self_path = page
        .as_ref()
        .map(|u| &u[url::Position::BeforePath..])
        .filter(|path| {
            path.starts_with('/')
                && !path.starts_with("//")
                && !root
                    .descendent_elements()
                    .any(|e| e.value().name() == "base")
        });
    let blocked = |n: ElementRef| {
        super::hidden(n, true, &segments, false, false)
            || access_marker(n)
            || super::noneditorial_attributes(n)
            || (n.value().name() != "a"
                && control_except_permalink(n, if n == heading { self_path } else { None }))
            || n.value().attrs().any(|(key, value)| match key {
                "data-status" => value.trim().eq_ignore_ascii_case("unpublished"),
                "data-published" => value.trim().eq_ignore_ascii_case("false") || value == "0",
                "data-hidden" => !value.trim().eq_ignore_ascii_case("false") && value != "0",
                "data-story-url" => value != url,
                _ => false,
            })
            || matches!(n.value().name(), "aside" | "form" | "footer")
            || n.attr("data-article-id").is_some()
            || n.attr("itemid").is_some_and(|u| u != url)
            || n.value().classes().any(|c| {
                parts.get(c) == Some(&false)
                    || super::ACCESS.is_match(c) && parts.get(c) != Some(&true)
            })
    };
    if heading
        .ancestors()
        .filter_map(ElementRef::wrap)
        .chain([heading])
        .any(blocked)
    {
        return None;
    }
    let description = open_graph(root, "og:description").map(normalize);
    let mut lines = Vec::new();
    for p in column.descendent_elements().filter(|n| {
        n.value().name() == "p"
            || (n.value().name() == "div" && n.attr("itemprop") == Some("description"))
    }) {
        let mut free = p.value().classes().any(|c| parts.get(c) == Some(&true));
        let outside = p
            .ancestors()
            .filter_map(ElementRef::wrap)
            .take_while(|a| *a != column)
            .any(|a| {
                free |= a.value().classes().any(|c| parts.get(c) == Some(&true));
                a.value().name() == "article" || blocked(a)
            });
        if outside
            || !free
            || blocked(p)
            || p.descendent_elements().filter(|n| *n != p).any(|n| {
                blocked(n)
                    || !matches!(
                        n.value().name(),
                        "a" | "b" | "i" | "strong" | "em" | "span" | "br"
                    )
            })
            || p.text().flat_map(str::chars).nth(39).is_none()
        {
            continue;
        }
        let line = normalize(&p.text().collect::<String>());
        if p.value().name() == "div" && description.as_ref() != Some(&line) {
            continue;
        }
        if !super::notice_only(&line) && !super::interstitial(&line) {
            lines.push(line);
        }
    }
    (!lines.is_empty()).then(|| lines.join("\n\n"))
}

// A menu layout can enclose the entire main. Recover just the visible
// paragraph after the headline when both fields match this URL's article.
fn public_lead(root: ElementRef, url: &str) -> Option<String> {
    use super::embedded;
    let mut headings = root
        .descendent_elements()
        .filter(|n| n.value().name() == "h1");
    let h = headings.next()?;
    let p = super::next_element(h)?;
    if url.is_empty()
        || headings.next().is_some()
        || p.value().name() != "p"
        || !named(p, "lead")
        || p.child_elements().next().is_some()
        || embedded::conflicting_url(root, url)
    {
        return None;
    }
    let main = p
        .ancestors()
        .filter_map(ElementRef::wrap)
        .find(|n| n.value().name() == "main")?;
    let shell = main.parent().and_then(ElementRef::wrap)?;
    if !named(shell, "menu-content")
        || shell.value().name() != "div"
        || !shell
            .parent()
            .and_then(ElementRef::wrap)
            .is_some_and(|v| v.value().name() == "body")
        || h.ancestors()
            .filter_map(ElementRef::wrap)
            .chain([h, p])
            .any(|n| {
                if inactive_control(n) || named(n, "fade-text") || named(n, "limited_summary") {
                    return true;
                }
                if n == shell {
                    super::unrelated_detail(n)
                        || embedded::conflicting_region(n, url)
                        || n.attr("role").is_some()
                        || n.value()
                            .classes()
                            .any(|c| c != "menu-content" && super::NOISE.is_match(c))
                } else {
                    contested(n, url)
                }
            })
    {
        return None;
    }
    let text = normalize(&p.text().collect::<String>());
    let headline = super::visible_heading(h, &HashSet::new());
    (text.chars().nth(49).is_some()
        && !headline.is_empty()
        && embedded::unique_meta(root, url, "description")? == text
        && super::article_declaration(p, |item| {
            // Only the page-level subscription flag is expected. Any other
            // disputed publication state rules out recovery.
            let mut publication = item.clone();
            if let Some(fields) = publication.as_object_mut() {
                fields.remove("isAccessibleForFree");
            }
            item["isAccessibleForFree"] == false
                && !embedded::disputed_state(&publication)
                && item.get("hasPart").is_none()
                && item["mainEntityOfPage"]["@id"] == url
                && item["headline"] == headline
                && item["description"] == text
        }) == Some(true))
    .then_some(text)
}

// Some layouts wait for CSS with the navigation and report under one mask.
// Only consider a top-level layout. Never reopen its hidden subtree.
fn loading_layout(e: ElementRef, heading: ElementRef, url: &str) -> bool {
    let mut links = HashSet::new();
    let plain_style = e.attr("style").is_some_and(|style| {
        super::inline_visibility(style) == (false, true)
            && style.split(';').all(|part| {
                let key = part.split(':').next().unwrap_or_default().trim();
                key.is_empty()
                    || key.eq_ignore_ascii_case("width")
                    || key.eq_ignore_ascii_case("visibility")
            })
    });
    e.value().name() == "div"
        && plain_style
        && e.value()
            .attrs()
            .all(|(k, _)| matches!(k, "id" | "class" | "style"))
        && !named(e, "hidden")
        && !named(e, "modal")
        && !named(e, "user-annotation")
        && !inactive(e)
        && !membership(e)
        && !super::embedded::conflicting_region(e, url)
        && e.descendent_elements()
            .take_while(|n| *n != heading)
            .filter(|n| {
                n.value().name() == "a"
                    && !std::iter::once(*n)
                        .chain(n.ancestors().filter_map(ElementRef::wrap))
                        .take_while(|a| a.id() != e.id())
                        .any(|a| {
                            hidden_control(a)
                                || named(a, "hidden")
                                || matches!(a.value().name(), "template" | "details" | "noscript")
                        })
            })
            .filter_map(|n| n.attr("href"))
            .filter_map(|h| h.split(['?', '#']).next())
            .filter(|h| h.starts_with('/') && !h.starts_with("//") && links.insert(*h))
            .nth(2)
            .is_some()
}

fn membership(n: ElementRef) -> bool {
    id_or_class(n).any(|s| {
        s.split([' ', '-', '_'])
            .any(|word| word.to_ascii_lowercase().starts_with("member"))
    })
}

// The publisher's selected title, headline, and description must identify the
// same story. Only read contiguous paragraphs under the confirmed opening.
pub(super) fn loading_lead(doc: &Html, url: &str, title: &str) -> Option<String> {
    use super::{embedded, owner_layout};
    let root = doc.root_element();
    let body = root.child_elements().find(|n| n.value().name() == "body")?;
    let mut nodes = body
        .descendent_elements()
        .filter(|n| matches!(n.value().name(), "h1" | "p"));
    let heading = nodes.next()?;
    let lead = nodes.next()?;
    let wrapper = heading
        .ancestors()
        .filter_map(ElementRef::wrap)
        .take_while(|n| *n != body)
        .last()?;
    if heading.value().name() != "h1"
        || owner_layout::linked_heading(heading)
        || lead.value().name() != "p"
        || !loading_layout(wrapper, heading, url)
        || !consecutive(wrapper, heading, lead)
        || nodes.any(|n| n.value().name() == "h1")
    {
        return None;
    }
    let full = embedded::unique_meta(root, url, "og:title")?.trim();
    let prefix = title
        .strip_suffix("...")
        .or_else(|| title.strip_suffix('…'));
    if title.is_empty()
        || normalize(&heading.text().collect::<String>()) != full
        || title != full
            && !prefix.is_some_and(|s| s.chars().nth(11).is_some() && full.starts_with(s))
        || matches!(
            embedded::matching_report(doc, full, url),
            embedded::ArticleRecord::Conflict
        )
        || embedded::disputed_publication_with(root, url, &["isMembersOnly"])
        || root.descendent_elements().any(|n| {
            n.value().name() == "meta"
                && [n.attr("name"), n.attr("property")]
                    .into_iter()
                    .flatten()
                    .any(|v| {
                        v.eq_ignore_ascii_case("visibility") || v.eq_ignore_ascii_case("access")
                    })
                && n.attr("content").is_some_and(super::denied_access)
        })
    {
        return None;
    }
    let reject = |n: ElementRef| {
        owner_layout::uncertain_source(n, url)
            || membership(n)
            || n.attr("data-story-url").is_some_and(|s| s != url)
            || n.value().name() != "a" && (inactive(n) || contested(n, url))
    };
    if [heading, lead].into_iter().any(|n| {
        n.ancestors()
            .filter_map(ElementRef::wrap)
            .any(|a| a != wrapper && reject(a))
    }) || heading.descendent_elements().any(reject)
    {
        return None;
    }
    let mut lines = Vec::new();
    for p in std::iter::once(lead).chain(lead.next_siblings().filter_map(ElementRef::wrap)) {
        if p.value().name() != "p" || p.descendent_elements().any(reject) {
            break;
        }
        let text = normalize(&p.text().collect::<String>());
        let linked = p
            .descendent_elements()
            .filter(|n| n.value().name() == "a")
            .flat_map(|n| n.text())
            .map(str::len)
            .sum::<usize>();
        if !text.contains(super::SENTENCE_ENDS) || linked > text.len() / 2 || service_prompt(&text)
        {
            break;
        }
        lines.push(text);
    }
    let summary =
        embedded::unique_meta(root, url, "description")?.trim_end_matches(['.', '…', ' ']);
    summary.chars().nth(39)?;
    let copy = lines.join("\n\n");
    let matches = |s: &str| copy.starts_with(s) || lines.concat().starts_with(s);
    (matches(summary)
        && super::open_graph(root, "og:description")
            .is_none_or(|s| matches(s.trim_end_matches(['.', '…', ' ']))))
    .then_some(copy)
}

/// A page control cannot establish that an otherwise empty result is news.
pub(super) fn service_prompt(text: &str) -> bool {
    super::interstitial(text)
        || super::notice_only(text)
        || [
            "subscribe ",
            "sign up ",
            "please enable javascript",
            "we use cookies ",
        ]
        .iter()
        .any(|s| {
            text.get(..s.len())
                .is_some_and(|start| start.eq_ignore_ascii_case(s))
        })
}

// Short public descriptions can be sales copy or reformatted headlines.
// Require new detail about the subject. Unspaced titles need a pair of
// shared bigrams or a shared term and a figure.
fn reporting_deck(title: &str, line: &str) -> bool {
    static PITCH: super::LazyLock<super::Regex> = super::LazyLock::new(|| {
        super::Regex::new(concat!(
            r"(?i)https?://|\b(?:subscribe (?:now|today|to)|(?:sign up|log in|sign in|register|",
            r"unlock|join us) (?:now|today|for|to|and)|(?:get|enjoy) (?:exclusive|unlimited) access|",
            r"(?:start|try) (?:a|your) free trial|create (?:a |your )(?:free )?account|",
            r"(?:get|read) the full (?:story|article)|continue reading|abonnez-vous|inscrivez-vous|",
            r"(?:découvrez|profitez de) notre offre|créez (?:un|votre) compte|",
            r"suscr[ií]bete|assine (?:agora|nossa))\b|",
            r"(?:请|立即|欢迎|马上)(?:订阅|登录|扫码|注册|点击|购买|开通)|(?:订阅|訂閱)我们|免费试用|",
            r"继续阅读|阅读全文|今すぐ購読|会員限定|会員登録|ログインして|続きを読む|今なら月額",
        )).unwrap()
    });
    if title.len() > 1024 || line.len() > 4096 || service_prompt(line) || PITCH.is_match(line) {
        return false;
    }
    let words = |s: &str| super::title_key(&s.replace(['’', '\''], " "));
    let key = words(title);
    let detail = words(line);
    let compact = detail.replace(' ', "");
    let head = key.replace(' ', "");
    if compact.chars().nth(29).is_none() || compact.contains(&head) || head.contains(&compact) {
        return false;
    }
    if !key.contains(' ') && !detail.contains(' ') {
        let letters: Vec<_> = head.chars().collect();
        let mut terms = letters
            .windows(2)
            .enumerate()
            .filter(|(_, w)| compact.contains(&w.iter().collect::<String>()));
        return line.contains(['、', '，', '。', '；'])
            && terms.next().is_some_and(|(i, first)| {
                compact.chars().any(char::is_numeric)
                    || terms.any(|(j, other)| j >= i + 2 && other != first)
            });
    }
    // A shared person or place alone does not tie two different events.
    // Check the subject beyond the opening words and require additional
    // detail before a short line can cancel a retry.
    fn terms(s: &str) -> impl Iterator<Item = &str> {
        s.split_whitespace()
            .map(|s| s.strip_prefix("ال").unwrap_or(s))
            .filter(|s| s.chars().nth(if s.is_ascii() { 3 } else { 2 }).is_some())
    }
    let subject = terms(&key).collect::<Vec<_>>();
    let extra = terms(&detail)
        .filter(|s| !subject.contains(s))
        .nth(2)
        .is_some();
    let mut shared = subject.iter().enumerate().filter(|(_, w)| {
        let stem = w.chars().take(6).collect::<String>();
        terms(&detail).any(|v| v.starts_with(&stem))
    });
    extra && shared.next().is_some() && shared.any(|(i, _)| i >= 2 || subject.len() == 2)
}

// Only story identity fields carry ownership. A locale, design class,
// tracking id or image URL is independent of the article's permalink.
fn other_owner(n: ElementRef, url: &str) -> bool {
    n.value().attrs().any(|(k, v)| match k {
        "itemid" | "data-url" | "data-post-url" | "data-story-url" | "data-page-url"
        | "data-article-url" | "data-canonical-url" => v != url,
        "content" if super::has_itemprop(n, "url") => v != url,
        _ => false,
    })
}

// A missing restricted region does not imply that the body is public.
// Require independent confirmation of a paid page in this case. Never
// accept a declaration whose matching region belongs to another story.
fn attached_body(root: ElementRef, body: ElementRef, class: &str, url: &str) -> bool {
    if other_owner(body, url) {
        return false;
    }
    let mut matched = false;
    for n in root
        .descendent_elements()
        .filter(|n| n.value().classes().any(|c| c.eq_ignore_ascii_case(class)))
    {
        if n.parent().as_ref().map(|p| p.id()) != Some(body.id())
            || other_owner(n, url)
            || !n.value().classes().any(|c| c == class)
        {
            return false;
        }
        matched = true;
    }
    matched
        || ["article.access", "article:access", "access"]
            .into_iter()
            .any(|key| {
                super::embedded::unique_meta(root, url, key).is_some_and(super::denied_access)
            })
}

// A short subtitle can lose to a sign-in message. Only take the line
// immediately after a verified headline, outside the article body. Metadata
// corroborates that line, but cannot supply any of the returned text.
pub(super) fn header_deck(doc: &Html, url: &str, title: &str) -> Option<String> {
    use super::{embedded, owner_layout};
    fn after(node: ElementRef<'_>) -> Option<ElementRef<'_>> {
        for n in node.next_siblings() {
            if n.value().as_text().is_some_and(|s| !s.trim().is_empty()) {
                return None;
            }
            if let Some(el) = ElementRef::wrap(n).filter(|e| e.value().name() != "style") {
                return Some(el);
            }
        }
        None
    }
    let root = doc.root_element();
    let mut headings = root
        .descendent_elements()
        .filter(|n| n.value().name() == "h1");
    let h = headings.next()?;
    let parent = h.parent().and_then(ElementRef::wrap)?;
    let sub = after(h).or_else(|| {
        (parent.value().name() == "div"
            && parent
                .child_elements()
                .all(|e| e == h || e.value().name() == "style")
            && parent
                .children()
                .all(|n| n.value().as_text().is_none_or(|s| s.trim().is_empty())))
        .then(|| after(parent))?
    })?;
    if headings.next().is_some()
        || title.is_empty()
        || sub.value().name() != "h2"
        || after(sub).is_some_and(|n| n.value().name() == "h2")
        || [h, sub].iter().any(|n| n.child_elements().next().is_some())
        || normalize(&h.text().collect::<String>()) != title
    {
        return None;
    }
    let line = normalize(&sub.text().collect::<String>());
    let meta = |k| embedded::unique_meta(root, url, k);
    let canonical = meta("og:url")?;
    let description = normalize(meta("og:description")?);
    if !reporting_deck(title, &line)
        || (description != line && description.strip_suffix('。') != Some(line.as_str()))
        || meta("og:type")? != "article"
        || normalize(meta("og:title")?) != title
        || url::Url::parse(embedded::permalink(url, Some(canonical))).ok()?
            != url::Url::parse(canonical).ok()?
        || embedded::conflicting_url(root, canonical)
    {
        return None;
    }
    let region: Vec<_> = [h, sub]
        .into_iter()
        .chain(h.ancestors().filter_map(ElementRef::wrap))
        .take(33)
        .collect();
    if region.len() > 32 {
        return None;
    }
    let streamed = region.iter().find(|n| n.attr("hidden").is_some()).copied();
    let mut placed = None;
    let mut insertion = Vec::new();
    let body = if let Some(segment) = streamed {
        if !region.iter().any(|n| n.value().name() == "hgroup") || after(h) != Some(sub) {
            return None;
        }
        insertion = completed_header(doc, segment)?;
        // A rule can target the final parent instead of the temporary hidden
        // container. Check the published tree when there are local styles.
        if root
            .descendent_elements()
            .any(|n| n.value().name() == "style")
        {
            let mut published = doc.clone();
            for &(source, dest) in &insertion {
                while let Some(child) = published.tree.get(source)?.first_child().map(|c| c.id()) {
                    published.tree.get_mut(dest)?.insert_id_before(child);
                }
                published.tree.get_mut(dest)?.detach();
                published.tree.get_mut(source)?.detach();
            }
            placed = Some(published);
        }
        None
    } else {
        // A placeholder in the header could retire this apparent
        // heading on completion. Never retain a fallback as the story.
        if region
            .iter()
            .copied()
            .filter(|n| n.value().name() == "main")
            .any(|main| {
                main.descendent_elements().any(|n| {
                    n.value().name() == "template"
                        && n.attr("id").is_some_and(|id| id.starts_with("B:"))
                })
            })
        {
            return None;
        }
        let mut bodies = root
            .descendent_elements()
            .filter(|n| n.value().name() == "article");
        let body = bodies.next()?;
        if bodies.next().is_some()
            || !region.iter().any(|n| n.value().name() == "main")
            || !region.iter().any(|n| {
                matches!(n.value().name(), "div" | "header" | "hgroup") && after(*n) == Some(body)
            })
        {
            return None;
        }
        Some(body)
    };
    let published = placed.as_ref().unwrap_or(doc);
    let region: Vec<_> = region
        .into_iter()
        .filter(|n| Some(*n) != streamed)
        .map(|n| ElementRef::wrap(published.tree.get(n.id())?))
        .collect::<Option<_>>()?;
    if region.iter().copied().any(|n| {
        inactive_control(n)
            || hidden(n, true, &HashSet::new(), false, false)
            || super::unrelated_detail(n)
            || super::story_focus::conflicting_context(n, canonical)
            || owner_layout::declared_conflict(n)
            || owner_layout::comment_markup(n)
            || other_owner(n, canonical)
            || matches!(
                n.value().name(),
                "article" | "details" | "s" | "del" | "strike" | "a"
            )
            || n.value().attrs().any(|(k, v)| match k {
                "data-story-id" | "data-post-id" | "data-article-id" | "data-id" => true,
                "data-version" | "data-edition" => !matches!(v, "current" | "published"),
                _ => false,
            })
    }) || owner_layout::styled_header(published.root_element(), &region)
    {
        return None;
    }
    // Require one unambiguous article declaration. A graph can have a
    // second entry for the same story restricting the apparent summary.
    let mut scripts = root.descendent_elements().filter(|n| {
        embedded::structured_script(*n)
            && n.text().any(|s| {
                s.contains("NewsArticle")
                    || s.contains("\"headline\"")
                    || s.contains("isAccessibleForFree")
                    || s.contains("\"hasPart\"")
            })
    });
    let script = scripts.next()?;
    if scripts.next().is_some()
        || other_owner(script, canonical)
        || owner_layout::declared_conflict(script)
        || script
            .ancestors()
            .filter_map(ElementRef::wrap)
            .chain([script])
            .any(|n| super::hidden_control(n) && !insertion.iter().any(|(id, _)| *id == n.id()))
    {
        return None;
    }
    let raw = script.text().next().filter(|s| s.len() <= 256 * 1024)?;
    let mut data: serde_json::Value = serde_json::from_str(raw).ok()?;
    // Lists often include harmless WebPage or BreadcrumbList metadata.
    // Reject any second article or access declaration in the same list.
    let mut item = if let Some(entries) = data.as_array_mut() {
        let mut candidates = entries.iter_mut().filter(|e| {
            e.get("isAccessibleForFree").is_some()
                || e.get("hasPart").is_some()
                || e.get("@graph").is_some()
                || e["@type"].as_str().is_some_and(|t| t.ends_with("Article"))
        });
        let first = candidates.next()?.take();
        if candidates.next().is_some() {
            return None;
        }
        first
    } else {
        data
    };
    let page = &item["mainEntityOfPage"];
    if item["@type"] != "NewsArticle"
        || item["isAccessibleForFree"] != false
        || item.get("@graph").is_some()
        || item.get("mainEntity").is_some()
        || normalize(item["headline"].as_str()?) != title
        || normalize(item["description"].as_str()?) != line
        || !(page == canonical || page["@id"] == canonical)
        || page.get("url").is_some_and(|v| v != canonical)
        || ["url", "canonicalUrl"]
            .iter()
            .any(|k| item.get(k).is_some_and(|v| v != canonical))
        || item
            .get("@id")
            .is_some_and(|v| v.as_str().and_then(|s| s.split('#').next()) != Some(canonical))
    {
        return None;
    }
    let fields = item.as_object_mut()?;
    fields.remove("isAccessibleForFree");
    match (body, fields.remove("hasPart")) {
        (Some(body), Some(parts)) => {
            let mut selectors = std::collections::HashMap::new();
            let regions = parts
                .as_array()
                .map_or(std::slice::from_ref(&parts), Vec::as_slice);
            if !read_parts(regions, &mut selectors) || selectors.len() != 1 {
                return None;
            }
            let (class, free) = selectors.into_iter().next()?;
            if free
                || !class
                    .trim_start_matches('-')
                    .starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
                || !attached_body(root, body, &class, canonical)
            {
                return None;
            }
        }
        (None, None) => {}
        _ => return None,
    }
    if embedded::disputed_state(&item) {
        return None;
    }
    Some(line)
}

// A completed insertion may sit inside another pending segment. Require
// every destination to be a bare placeholder leading directly to the body.
fn completed_header<'a>(
    doc: &'a Html,
    mut segment: ElementRef<'a>,
) -> Option<Vec<(super::NodeId, super::NodeId)>> {
    let mut chain = Vec::new();
    let mut slots = std::collections::HashMap::new();
    let completed = super::stream::completed_segments(doc, &mut slots);
    for _ in 0..=slots.len().min(31) {
        let id = segment.attr("id")?;
        if segment.value().name() != "div"
            || segment.attr("hidden").is_none()
            || segment.value().attrs().count() != 2
            || !completed.contains(id)
            || segment.parent().and_then(ElementRef::wrap)?.value().name() != "body"
        {
            return None;
        }
        let dest = ElementRef::wrap(doc.tree.get(*slots.get(id)?)?)?;
        if dest.value().name() != "template" || dest.value().attrs().count() != 1 {
            return None;
        }
        if dest.attr("id")?.starts_with("B:") {
            // With local CSS, fallback siblings can affect :only-child
            // and :nth-of-type after replacement. Require a bare boundary.
            let mut following = dest
                .next_siblings()
                .filter(|n| !n.value().as_text().is_some_and(|t| t.trim().is_empty()));
            let end =
                following.position(|n| n.value().as_comment().is_some_and(|s| &**s == "/$"))?;
            if end != 0
                && doc
                    .root_element()
                    .descendent_elements()
                    .any(|n| n.value().name() == "style")
            {
                return None;
            }
        }
        chain.push((segment.id(), dest.id()));
        segment = dest.parent().and_then(ElementRef::wrap)?;
        if segment.value().name() == "body" {
            return Some(chain);
        }
    }
    None
}
