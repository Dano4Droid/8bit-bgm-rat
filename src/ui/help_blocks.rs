//! Help topic data and its rendering into width-sized blocks.
//!
//! [`Topic`]s are hand-authored ordered data. Rendering lays each binding
//! entry out once for a given inner width: two-column with wrapped actions,
//! or stacked when the width cannot hold the key column plus one action
//! character. Page boundaries are the paginator's job, not the data's.

/// One block inside a help topic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TopicBlock {
    /// A named sub-section of the topic.
    Subheading(&'static str),
    /// A key label and what it does.
    Entry {
        /// The key label shown in the key column.
        key: &'static str,
        /// The action shown in the action column.
        action: &'static str,
    },
}

impl TopicBlock {
    /// A binding entry.
    pub const fn entry(key: &'static str, action: &'static str) -> Self {
        Self::Entry { key, action }
    }

    /// A sub-section heading.
    pub const fn subheading(title: &'static str) -> Self {
        Self::Subheading(title)
    }
}

/// One help topic: a title and its ordered blocks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Topic {
    /// The topic heading.
    pub title: &'static str,
    /// Subheadings and binding entries, in order.
    pub blocks: &'static [TopicBlock],
}

/// Two spaces of indent before the key column.
const INDENT: usize = 2;
/// Spaces between the longest key label and the action column.
const KEY_GAP: usize = 2;

/// How entries lay out at one inner width, derived once per keymap.
struct EntryLayout {
    inner_width: usize,
    longest_key: usize,
    key_column: usize,
    stacked: bool,
    /// Stacked indent; dropped at inner widths of two or fewer so the text
    /// itself stays reachable instead of being clipped behind the indent.
    indent: &'static str,
    /// Text width beside the stacked indent.
    available: usize,
}

impl EntryLayout {
    fn new(inner_width: usize, longest_key: usize) -> Self {
        let key_column = INDENT + longest_key + KEY_GAP;
        let indent = if inner_width > INDENT { "  " } else { "" };
        Self {
            inner_width,
            longest_key,
            key_column,
            stacked: inner_width <= key_column,
            indent,
            available: (inner_width - indent.len()).max(1),
        }
    }
}

/// A block rendered for one width, ready to paginate.
#[derive(Debug, Clone)]
pub(crate) struct RenderedBlock {
    pub(crate) topic: usize,
    pub(crate) subheading: Option<&'static str>,
    pub(crate) blank_before: bool,
    pub(crate) heading: bool,
    pub(crate) lines: Vec<String>,
    pub(crate) cont_header: Vec<String>,
}

impl RenderedBlock {
    fn heading(
        topic: usize,
        subheading: Option<&'static str>,
        blank_before: bool,
        title: String,
    ) -> Self {
        Self {
            topic,
            subheading,
            blank_before,
            heading: true,
            lines: vec![title],
            cont_header: Vec::new(),
        }
    }
}

/// Render every topic block for `inner_width`. The key column is derived
/// once across the whole keymap from the longest key label.
pub(crate) fn build_blocks(topics: &[Topic], inner_width: usize) -> Vec<RenderedBlock> {
    let longest_key = topics
        .iter()
        .flat_map(|topic| topic.blocks)
        .filter_map(|block| match block {
            TopicBlock::Entry { key, .. } => Some(key.chars().count()),
            TopicBlock::Subheading(_) => None,
        })
        .max()
        .unwrap_or(0);
    let layout = EntryLayout::new(inner_width, longest_key);

    let mut blocks = Vec::new();
    for (topic_index, topic) in topics.iter().enumerate() {
        blocks.push(RenderedBlock::heading(
            topic_index,
            None,
            topic_index > 0,
            topic.title.to_owned(),
        ));
        let mut active_subheading = None;
        for (block_index, block) in topic.blocks.iter().enumerate() {
            match *block {
                TopicBlock::Subheading(title) => {
                    active_subheading = Some(title);
                    blocks.push(RenderedBlock::heading(
                        topic_index,
                        Some(title),
                        block_index > 0,
                        title.to_owned(),
                    ));
                }
                TopicBlock::Entry { key, action } => blocks.push(RenderedBlock {
                    topic: topic_index,
                    subheading: active_subheading,
                    blank_before: false,
                    heading: false,
                    lines: render_entry(key, action, &layout),
                    cont_header: render_cont_header(key, &layout),
                }),
            }
        }
    }
    blocks
}

fn render_entry(key: &str, action: &str, layout: &EntryLayout) -> Vec<String> {
    if layout.stacked {
        let mut lines = wrap_indented(key, layout);
        lines.extend(wrap_indented(action, layout));
        lines
    } else {
        let action_width = layout.inner_width - layout.key_column;
        let mut lines = Vec::new();
        for (index, chunk) in wrap_text(action, action_width).into_iter().enumerate() {
            if index == 0 {
                lines.push(format!(
                    "{}{key:<longest_key$}{}{chunk}",
                    " ".repeat(INDENT),
                    " ".repeat(KEY_GAP),
                    longest_key = layout.longest_key,
                ));
            } else {
                lines.push(format!("{}{chunk}", " ".repeat(layout.key_column)));
            }
        }
        lines
    }
}

fn render_cont_header(key: &str, layout: &EntryLayout) -> Vec<String> {
    let label = format!("{key} (cont.)");
    if !layout.stacked {
        let candidate = format!(
            "{}{label:<longest_key$}",
            " ".repeat(INDENT),
            longest_key = layout.longest_key,
        )
        .trim_end()
        .to_owned();
        if candidate.chars().count() <= layout.inner_width {
            return vec![candidate];
        }
    }
    wrap_indented(&label, layout)
}

/// Wrap `text` to the stacked width, prefixing every line with the indent.
fn wrap_indented(text: &str, layout: &EntryLayout) -> Vec<String> {
    wrap_text(text, layout.available)
        .into_iter()
        .map(|chunk| format!("{}{chunk}", layout.indent))
        .collect()
}

/// Greedy word wrap; a word longer than `width` is hard-broken.
fn wrap_text(text: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut chunks: Vec<String> = Vec::new();
    let mut current = String::new();
    for word in text.split(' ').filter(|word| !word.is_empty()) {
        if word.chars().count() > width {
            if !current.is_empty() {
                chunks.push(std::mem::take(&mut current));
            }
            let chars: Vec<char> = word.chars().collect();
            let mut start = 0;
            while chars.len() - start > width {
                chunks.push(chars[start..start + width].iter().collect());
                start += width;
            }
            current = chars[start..].iter().collect();
            continue;
        }
        if current.is_empty() {
            current.push_str(word);
        } else if current.chars().count() + 1 + word.chars().count() <= width {
            current.push(' ');
            current.push_str(word);
        } else {
            chunks.push(std::mem::take(&mut current));
            current.push_str(word);
        }
    }
    if !current.is_empty() {
        chunks.push(current);
    }
    if chunks.is_empty() {
        chunks.push(String::new());
    }
    chunks
}
