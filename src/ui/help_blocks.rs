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
const INDENT_SPACES: &str = "  ";
const KEY_GAP_SPACES: &str = "  ";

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
    let key_column = INDENT + longest_key + KEY_GAP;
    let stacked = inner_width <= key_column;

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
                    lines: render_entry(key, action, inner_width, longest_key, key_column, stacked),
                    cont_header: render_cont_header(key, inner_width, longest_key, stacked),
                }),
            }
        }
    }
    blocks
}

fn render_entry(
    key: &str,
    action: &str,
    inner_width: usize,
    longest_key: usize,
    key_column: usize,
    stacked: bool,
) -> Vec<String> {
    if stacked {
        let available = inner_width.saturating_sub(INDENT).max(1);
        let mut lines: Vec<String> = wrap_text(key, available)
            .into_iter()
            .map(|chunk| format!("{INDENT_SPACES}{chunk}"))
            .collect();
        lines.extend(
            wrap_text(action, available)
                .into_iter()
                .map(|chunk| format!("{INDENT_SPACES}{chunk}")),
        );
        lines
    } else {
        let action_width = inner_width - key_column;
        let mut lines = Vec::new();
        for (index, chunk) in wrap_text(action, action_width).into_iter().enumerate() {
            if index == 0 {
                lines.push(format!(
                    "{INDENT_SPACES}{key:<longest_key$}{KEY_GAP_SPACES}{chunk}"
                ));
            } else {
                lines.push(format!("{}{chunk}", " ".repeat(key_column)));
            }
        }
        lines
    }
}

fn render_cont_header(
    key: &str,
    inner_width: usize,
    longest_key: usize,
    stacked: bool,
) -> Vec<String> {
    let label = format!("{key} (cont.)");
    if !stacked {
        let candidate = format!("{INDENT_SPACES}{label:<longest_key$}")
            .trim_end()
            .to_owned();
        if candidate.chars().count() <= inner_width {
            return vec![candidate];
        }
    }
    let available = inner_width.saturating_sub(INDENT).max(1);
    wrap_text(&label, available)
        .into_iter()
        .map(|chunk| format!("{INDENT_SPACES}{chunk}"))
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
