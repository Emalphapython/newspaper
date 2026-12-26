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
                    || matches!(e.value().name(), "aside" | "nav")
            })
    {
        return None;
    }
    Some(node)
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
