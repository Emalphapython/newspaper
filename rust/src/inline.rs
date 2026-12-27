use ego_tree::{NodeId, NodeRef};
use scraper::node::{Element, Node};

use crate::normalize;

#[derive(Default)]
pub(crate) struct InlineText {
    raw: String,
    breaks: Vec<usize>,
    context: Option<NodeId>,
}

impl InlineText {
    pub(crate) fn push_text(&mut self, text: &str, node: NodeRef<Node>, block: NodeId) {
        let context = inline_context(node, block);
        if self.context != context && !self.raw.is_empty() {
            self.raw.push(' ');
        }
        self.raw.push_str(text);
        self.context = context;
    }

    pub(crate) fn push_run(&mut self, text: &str) {
        self.raw.push_str(text);
    }

    pub(crate) fn push_break(&mut self) {
        self.breaks.push(self.raw.len());
        self.raw.push(' ');
    }

    pub(crate) fn prepend_heading(&mut self, heading: &str) {
        let prefix = format!("{heading} ");
        for offset in &mut self.breaks {
            *offset += prefix.len();
        }
        self.raw.insert_str(0, &prefix);
    }

    pub(crate) fn raw(&self) -> &str {
        &self.raw
    }

    pub(crate) fn render(self, normalized: String) -> String {
        if self.breaks.is_empty() {
            return normalized;
        }

        let mut rendered = String::with_capacity(normalized.len() + self.breaks.len());
        let mut start = 0;
        for end in self.breaks {
            rendered.push_str(&normalize(&self.raw[start..end]));
            rendered.push_str("\n\n");
            start = end + 1;
        }
        rendered.push_str(&normalize(&self.raw[start..]));
        rendered
    }
}

// Newspaper joins text nodes across retained elements with spaces. Its cleaner
// and formatter strip the common inline wrappers before joining those nodes.
fn inline_context(node: NodeRef<Node>, block: NodeId) -> Option<NodeId> {
    for ancestor in node.ancestors() {
        if ancestor.id() == block {
            break;
        }
        let tag = ancestor.value().as_element()?.name();
        match tag {
            "b" | "strong" | "i" | "em" | "sup" | "span" => {}
            "a" => {
                // The Python cleaner pads anchors when rebuilding prose from
                // text directly inside these containers.
                if ancestor.parent().is_some_and(|parent| {
                    parent
                        .value()
                        .as_element()
                        .is_some_and(|element| matches!(element.name(), "div" | "section"))
                }) {
                    return Some(ancestor.id());
                }
            }
            _ => return Some(ancestor.id()),
        }
    }
    None
}

pub(crate) fn slide_item(element: &Element) -> bool {
    element.name() == "li"
        && element.attr("class").is_some_and(|classes| {
            classes
                .split_ascii_whitespace()
                .any(|class| class == "slide")
        })
}

pub(crate) fn join_passages(
    passages: impl IntoIterator<Item = (String, Option<NodeId>)>,
) -> String {
    let mut body = String::new();
    let mut previous_group = None;
    for (text, group) in passages {
        if !body.is_empty() {
            if group.is_some() && group == previous_group {
                if !body.ends_with('\n') && !text.starts_with('\n') {
                    body.push(' ');
                }
            } else {
                body.push_str("\n\n");
            }
        }
        body.push_str(&text);
        previous_group = group;
    }
    body
}
