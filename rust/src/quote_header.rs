use super::{
    access_marker, hidden, id_or_class, named, visible_heading, ElementRef, HashSet, Html,
    RESTRICTED,
};

fn one<'a>(root: ElementRef<'a>, test: impl Fn(ElementRef<'a>) -> bool) -> Option<ElementRef<'a>> {
    let mut candidates = root
        .descendants()
        .filter_map(ElementRef::wrap)
        .filter(|e| test(*e));
    let node = candidates.next()?;
    let segments = HashSet::new();
    if candidates.next().is_some()
        || std::iter::once(node)
            .chain(node.ancestors().filter_map(ElementRef::wrap))
            .any(|e| {
                access_marker(e)
                    || hidden(e, true, &segments, false, false)
                    || e.value().name() == "aside"
            })
    {
        return None;
    }
    Some(node)
}

// A peer list may outscore the profile. Some rows vanish during link
// scoring, so check every link in the original list, in publisher order.
fn peers(list: ElementRef, rows: &[serde_json::Value], page: &url::Url) -> bool {
    if !matches!(list.value().name(), "ul" | "ol") || list.child_elements().count() != rows.len() {
        return false;
    }
    list.child_elements().zip(rows).all(|(li, row)| {
        let mut links = li.child_elements().filter(|e| e.value().name() == "a");
        let Some(link) = links.next() else {
            return false;
        };
        let Some(dest) = link.attr("href").and_then(|s| page.join(s).ok()) else {
            return false;
        };
        li.value().name() == "li"
            && links.next().is_none()
            && dest.origin() == page.origin()
            && dest.path().trim_end_matches('/') != page.path().trim_end_matches('/')
            && row["url"] == dest.as_str()
            && row["item"].get("url").is_none_or(|s| s == dest.as_str())
            && row["item"]["name"] == super::normalize(&link.text().collect::<String>())
    })
}

// A profile is supplementary. Require a plain visible path with no
// interactive controls or custom display/access logic.
fn plain(e: ElementRef, url: &str) -> bool {
    std::iter::once(e)
        .chain(e.ancestors().filter_map(ElementRef::wrap))
        .all(|n| {
            !super::owner_layout::uncertain_source(n, url)
                && !matches!(n.value().name(), "a" | "article")
                && !n.value().attrs().any(|(key, _)| {
                    matches!(
                        key,
                        "data-symbol" | "data-instrument" | "data-ticker" | "data-asset"
                    )
                })
        })
}

// Supplement only a selection made up entirely of prices for other assets.
// The page's subject must independently match the visible profile.
pub(super) fn profile(doc: &Html, url: &str, article: &super::Article) -> Option<String> {
    use super::{embedded, normalize};
    let page_url = url::Url::parse(url).ok()?;
    let mut labels = HashSet::new();
    for row in article.text.split("\n\n") {
        let (label, numbers) = row
            .strip_suffix('%')?
            .split_once(['$', '€', '¥', '₩', '£', '₹'])?;
        if !numbers.contains(|c: char| c.is_ascii_digit())
            || !numbers
                .chars()
                .all(|c| c.is_ascii_digit() || " .,+-".contains(c))
        {
            return None;
        }
        labels.insert(label.trim());
    }
    let root = doc.root_element();
    if labels.len() < 3
        || embedded::unique_meta(root, url, "og:url")? != url
        || embedded::conflicting_url(root, url)
        || root
            .descendent_elements()
            .any(|e| matches!(e.value().name(), "base" | "article") || super::article_body(e))
    {
        return None;
    }
    let mut scripts = root
        .descendent_elements()
        .filter(|e| embedded::structured_script(*e));
    let script = scripts.next()?;
    if scripts.next().is_some()
        || super::hidden_control(script)
        || embedded::conflicting_region(script, url)
        || !plain(script.parent().and_then(ElementRef::wrap)?, url)
    {
        return None;
    }
    let raw = script.text().next().filter(|s| s.len() <= 262144)?;
    let data: serde_json::Value = serde_json::from_str(raw).ok()?;
    let graph = data["@graph"].as_array()?;
    let mut pages = graph.iter().filter(|o| o["@type"] == "WebPage");
    let page = pages.next()?;
    let id = page["about"]["@id"].as_str()?;
    let (owner, fragment) = id.split_once('#')?;
    let mut subjects = graph.iter().filter(|o| o["@id"] == id);
    let subject = subjects.next()?;
    let name = subject["name"].as_str()?.trim();
    let names_subject = |s: &str| {
        s.strip_prefix(name)
            .is_some_and(|t| t.is_empty() || t.starts_with([' ', '(', '（']))
    };
    if pages.next().is_some()
        || subjects.next().is_some()
        || fragment.is_empty()
        || (!owner.is_empty() && owner != url)
        || subject["@type"] != "Thing"
        || page["about"].as_object()?.len() != 1
        || page.get("mainEntity").is_some()
        || page["url"] != url
        || subject["url"] != url
        || name.is_empty()
        || labels.contains(name)
        || embedded::disputed_state_with(&data, &["isMembersOnly"])
        || !names_subject(&article.title)
        || page["name"].as_str().is_some_and(|s| !names_subject(s))
        || graph
            .iter()
            .any(|o| o["@type"].as_str().is_some_and(|s| s.ends_with("Article")))
    {
        return None;
    }
    let main = one(root, |e| e.value().name() == "main")?;
    let title = one(main, |e| e.value().name() == "h1")?;
    let description = normalize(subject["description"].as_str()?);
    if !plain(title, url)
        || !names_subject(&visible_heading(title, &HashSet::new()))
        || !names_subject(&description)
        || description.chars().nth(79).is_none()
    {
        return None;
    }
    let profile = one(main, |e| {
        matches!(e.value().name(), "div" | "p")
            && e.child_elements().next().is_none()
            && normalize(&e.text().collect::<String>()) == description
    })?;
    if !plain(profile, url) {
        return None;
    }
    let rows = graph
        .iter()
        .filter(|o| {
            o["@type"] == "ItemList"
                && o["name"] != article.title
                && o.get("mainEntityOfPage").is_none()
        })
        .filter_map(|o| o["itemListElement"].as_array())
        .find(|rows| {
            let names: HashSet<_> = rows
                .iter()
                .filter_map(|row| row["item"]["name"].as_str())
                .collect();
            !names.contains(name) && labels.is_subset(&names)
        })?;
    one(main, |e| peers(e, rows, &page_url))?;
    Some(normalize(&profile.text().collect::<String>()))
}

// A chart's quote is a single snapshot. Never mix fields from other instruments,
// watchlists or after-hours panels, even if a primary field is absent.
pub(super) fn snapshot(doc: &Html, url: &str, title: &str, body: &str) -> Option<String> {
    let symbol = url
        .trim_end_matches('/')
        .strip_suffix("/seasonality")?
        .rsplit_once("/quote/")?
        .1;
    if symbol.is_empty() || symbol.contains('/') {
        return None;
    }
    let segments = HashSet::new();
    let header = one(doc.root_element(), |e| {
        e.attr("data-testid") == Some("quote-hdr")
    })?;
    // Instrument and access declarations can be inherited from a wrapper.
    // Reject mixed headers instead of guessing which fields belong together.
    if header
        .ancestors()
        .chain(header.descendants())
        .filter_map(ElementRef::wrap)
        .any(|e| {
            e.attr("data-symbol").is_some_and(|s| s != symbol)
                || e.attr("inert").is_some()
                || access_marker(e)
                || id_or_class(e).any(|value| RESTRICTED.is_match(value))
        })
    {
        return None;
    }
    let name = visible_heading(one(header, |e| e.value().name() == "h1")?, &segments);
    if !name.ends_with(&format!("({symbol})")) || !title.starts_with(&name) {
        return None;
    }
    let exchange = visible_heading(one(header, |e| named(e, "exchange"))?, &segments);
    let panel = one(header, |e| {
        e.attr("data-testid") == Some("price-statistic") && named(e, "primary")
    })?;
    if exchange.is_empty() {
        return None;
    }
    let field = |key| {
        let s = visible_heading(
            one(panel, |e| e.attr("data-testid") == Some(key))?,
            &segments,
        );
        (s.bytes().any(|b| b.is_ascii_digit())
            && s.chars()
                .all(|c| c.is_ascii_digit() || ".,+-−%()".contains(c)))
        .then_some(s)
    };
    let price = field("qsp-price")?;
    let change = field("qsp-price-change")?;
    let percent = field("qsp-price-change-percent")?;
    if body.contains(&price) || !percent.contains('%') {
        return None;
    }
    let time = visible_heading(one(panel, |e| named(e, "marketTimeNotice"))?, &segments);
    if time.is_empty() {
        return None;
    }
    Some(format!(
        "{name}\n\n{exchange} {price} {change} {percent}\n\n{time}\n\n{body}"
    ))
}
