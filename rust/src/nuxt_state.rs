//! Nuxt serializes a graph of references. Only walk a fixed news route,
//! never recursively expand attacker-controlled aliases or scan other cards.
use super::embedded::{active_script, conflicting_url, unpublished_or_restricted};
use super::{hidden_control, normalize, open_graph};
use scraper::{ElementRef, Html};
use serde_json::Value;

struct Payload<'a>(&'a [Value]);
impl<'a> Payload<'a> {
    fn at(&self, id: &Value) -> Option<&'a Value> {
        self.0.get(usize::try_from(id.as_u64()?).ok()?)
    }
    fn record(&self, mut value: &'a Value) -> Option<&'a Value> {
        if let Some(tag) = value.as_array() {
            if tag.len() != 2 || !matches!(tag[0].as_str()?, "ShallowReactive" | "Reactive") {
                return None;
            }
            value = self.at(&tag[1])?;
        }
        let fields = value.as_object()?;
        if fields.len() > 128 || fields.contains_key("hasPart") {
            return None;
        }
        // Materialize only scalar flags for the shared publication/access
        // checks. A non-scalar in an access field must fail closed.
        let mut flags = serde_json::Map::new();
        for (key, id) in fields {
            let field = self.at(id)?;
            let flag = match field {
                Value::Bool(_) | Value::Number(_) | Value::Null => field.clone(),
                Value::String(s) if s.len() < 32 => field.clone(),
                _ => Value::Array(vec![]),
            };
            flags.insert(key.clone(), flag);
        }
        (!unpublished_or_restricted(&Value::Object(flags))).then_some(value)
    }
}

pub(super) fn recover(doc: &Html, html: &str, url: &str) -> Option<String> {
    if !html.contains("data-nuxt-data") && !html.contains("__NUXT_DATA__") {
        return None;
    }
    let root = doc.root_element();
    let (_, path) = url.strip_prefix("https://")?.split_once('/')?;
    let slug = path.strip_prefix("news/")?;
    if slug.is_empty()
        || slug.contains(['/', '?', '#'])
        || open_graph(root, "og:type")? != "article"
        || open_graph(root, "og:url")? != url
        || conflicting_url(root, url)
    {
        return None;
    }
    let mut scripts = root.descendent_elements().filter(|e| {
        active_script(*e)
            && (e.attr("id") == Some("__NUXT_DATA__") || e.attr("data-nuxt-data").is_some())
    });
    let script = scripts.next()?;
    let raw = script.text().next()?;
    if scripts.next().is_some()
        || script.attr("type") != Some("application/json")
        || raw.len() > 1024 * 1024
        || hidden_control(script)
        || script
            .ancestors()
            .filter_map(ElementRef::wrap)
            .any(hidden_control)
    {
        return None;
    }
    let values: Vec<Value> = serde_json::from_str(raw).ok()?;
    let state = Payload(&values);
    let page = state.record(values.first()?)?;
    if state.at(&page["serverRendered"])? != true
        || state.at(&page["path"])?.as_str()?.strip_prefix('/')? != path
    {
        return None;
    }
    let data = state.record(state.at(&page["data"])?)?;
    let reply = state.record(state.at(data.get(format!("news-{slug}"))?)?)?;
    if state.at(&reply["status_code"])? != 200 || state.at(&reply["message"])? != "Success" {
        return None;
    }
    let story = state.record(state.at(&reply["data"])?)?;
    let title = state.at(&story["title"])?.as_str()?;
    let og_title = open_graph(root, "og:title")?;
    let published = state.at(&story["publish_at"])?.as_str()?;
    super::date::resolve("", &[published.to_owned()])?;
    let timestamp = published.split_once('T')?;
    if title.trim().is_empty()
        || open_graph(root, "og:image:alt")? != title
        || (og_title != title
            && og_title != format!("{title} | {}", open_graph(root, "og:site_name")?))
        || state.at(&story["type"])? != "NEWS"
        || story
            .get("status")
            .is_some_and(|id| state.at(id).and_then(Value::as_str) != Some("published"))
        || story
            .get("url")
            .is_some_and(|id| state.at(id).and_then(Value::as_str) != Some(url))
        || state.at(&story["slug"])? != slug
        || state.at(&story["meta_description"])? != open_graph(root, "og:description")?
        || timestamp.0.len() != 10
        || timestamp.1.len() < 8
    {
        return None;
    }
    let body = state.at(&story["body"])?.as_str()?;
    if body.len() > 256 * 1024 {
        return None;
    }
    let fragment = Html::parse_fragment(body);
    let mut paragraphs = Vec::new();
    for p in fragment.root_element().child_elements() {
        if p.value().name() != "p"
            || p.child_elements().next().is_some()
            || hidden_control(p)
            || p.value().attrs().any(|(k, _)| k != "style")
            || p.attr("style").is_some_and(|style| {
                style.split(';').map(str::trim).any(|decl| {
                    !decl.is_empty()
                        && !matches!(
                            decl.split_once(':').map(|(k, _)| k.trim()),
                            Some("margin" | "font-size" | "line-height" | "color" | "text-align")
                        )
                })
            })
        {
            return None;
        }
        let text = normalize(&p.text().collect::<String>());
        if !text.is_empty() {
            paragraphs.push(text)
        }
    }
    let text = paragraphs.join("\n\n");
    (paragraphs.len() >= 2 && text.chars().nth(119).is_some()).then_some(text)
}
