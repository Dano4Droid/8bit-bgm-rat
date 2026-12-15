//! Height-aware pagination for the help overlay.
//!
//! [`super::help_blocks`] renders the topic data for a width; this module
//! flows those blocks into pages for the current inner height. Topics flow
//! continuously across pages, whole entries stay together unless one entry
//! is taller than a page, and a continuation page restates its topic (and
//! active subheading) heading.

use super::help_blocks::{RenderedBlock, Topic, build_blocks};

/// Paginate `topics` into pages of `inner_height` lines at `inner_width`.
pub fn pages(topics: &[Topic], inner_width: usize, inner_height: usize) -> Vec<Vec<String>> {
    if inner_width == 0 || inner_height == 0 {
        return vec![Vec::new()];
    }
    let blocks = build_blocks(topics, inner_width);
    if inner_height < 3 {
        return slice_pages_from(&blocks, 0, 0, inner_height);
    }
    let titles: Vec<&str> = topics.iter().map(|topic| topic.title).collect();
    let mut pager = NormalPager::new(&blocks, &titles, inner_height);
    match pager.run() {
        Ok(()) => pager.pages,
        Err((index, offset)) => {
            // The heading chain plus its first entry cannot fit a fresh
            // page: pages already emitted keep their headings, and the
            // rest of the stream falls back to plain slices.
            let mut pages = std::mem::take(&mut pager.pages);
            pages.extend(slice_pages_from(&blocks, index, offset, inner_height));
            pages
        }
    }
}

/// Plain physical-line slices with no heading guarantees, for tiny bodies
/// and for the remainder of a stream whose heading chain cannot fit.
fn slice_pages_from(
    blocks: &[RenderedBlock],
    start: usize,
    entry_offset: usize,
    height: usize,
) -> Vec<Vec<String>> {
    let started = start > 0 || entry_offset > 0;
    let mut stream: Vec<String> = Vec::new();
    for (index, block) in blocks.iter().enumerate().skip(start) {
        if block.blank_before && (started || !stream.is_empty()) {
            stream.push(String::new());
        }
        let lines = if index == start && entry_offset > 0 {
            &block.lines[entry_offset..]
        } else {
            &block.lines[..]
        };
        stream.extend(lines.iter().cloned());
    }
    if stream.is_empty() {
        return vec![Vec::new()];
    }
    stream.chunks(height).map(<[String]>::to_vec).collect()
}

/// The lines that restate a split topic at the top of a continuation page.
fn seed_lines(block: &RenderedBlock, entry_offset: usize, topic_title: &str) -> Vec<String> {
    let mut seed = vec![format!("{topic_title} (cont.)")];
    if entry_offset > 0 {
        if let Some(subheading) = block.subheading {
            seed.push(subheading.to_owned());
        }
        seed.extend(block.cont_header.iter().cloned());
    } else if !block.heading
        && let Some(subheading) = block.subheading
    {
        seed.push(subheading.to_owned());
    }
    seed
}

/// The normal-rules paginator. `Err((index, offset))` means the heading
/// chain plus its first entry cannot fit a fresh page at that block, so the
/// caller slices the remaining stream instead.
struct NormalPager<'a> {
    blocks: &'a [RenderedBlock],
    titles: &'a [&'static str],
    height: usize,
    pages: Vec<Vec<String>>,
    current: Vec<String>,
    blocks_on_page: usize,
    last_topic: Option<usize>,
    placed_any: bool,
}

impl<'a> NormalPager<'a> {
    fn new(blocks: &'a [RenderedBlock], titles: &'a [&'static str], height: usize) -> Self {
        Self {
            blocks,
            titles,
            height,
            pages: Vec::new(),
            current: Vec::new(),
            blocks_on_page: 0,
            last_topic: None,
            placed_any: false,
        }
    }

    fn remaining(&self) -> usize {
        self.height.saturating_sub(self.current.len())
    }

    fn push_page(&mut self) {
        self.pages.push(std::mem::take(&mut self.current));
        self.blocks_on_page = 0;
    }

    /// Seed a continuation page with its restated headings. Returns false
    /// when the chain fills the whole page.
    fn seed_for(&mut self, index: usize, entry_offset: usize) -> bool {
        if !self.current.is_empty() || self.blocks_on_page > 0 || !self.placed_any {
            return true;
        }
        let block = &self.blocks[index];
        if self.last_topic != Some(block.topic) {
            return true;
        }
        let seed = seed_lines(block, entry_offset, self.titles[block.topic]);
        if seed.len() >= self.height {
            return false;
        }
        self.current.extend(seed);
        true
    }

    fn place_heading(&mut self, index: usize) {
        let block = &self.blocks[index];
        if block.blank_before && self.blocks_on_page > 0 {
            self.current.push(String::new());
        }
        self.current.extend(block.lines.iter().cloned());
        self.blocks_on_page += 1;
        self.last_topic = Some(block.topic);
        self.placed_any = true;
    }

    fn place_piece(&mut self, index: usize, piece: &[String]) {
        self.current.extend(piece.iter().cloned());
        self.blocks_on_page += 1;
        self.last_topic = Some(self.blocks[index].topic);
        self.placed_any = true;
    }

    fn run(&mut self) -> Result<(), (usize, usize)> {
        let mut index = 0;
        let mut offset = 0;
        while index < self.blocks.len() {
            if self.blocks[index].heading {
                if !self.seed_for(index, 0) {
                    return Err((index, offset));
                }
                // The heading chain and its first entry must share the page.
                let mut chain_end = index;
                let mut chain_height = 0;
                let mut chain_blocks_on_page = self.blocks_on_page;
                while chain_end < self.blocks.len() && self.blocks[chain_end].heading {
                    let heading = &self.blocks[chain_end];
                    if heading.blank_before && chain_blocks_on_page > 0 {
                        chain_height += 1;
                    }
                    chain_height += heading.lines.len();
                    chain_blocks_on_page += 1;
                    chain_end += 1;
                }
                let first_entry =
                    (chain_end < self.blocks.len()).then(|| self.blocks[chain_end].lines.len());
                let fits = match first_entry {
                    None => chain_height <= self.remaining(),
                    Some(lines) if lines > self.height => chain_height < self.remaining(),
                    Some(lines) => chain_height + lines <= self.remaining(),
                };
                if fits {
                    for heading_index in index..chain_end {
                        self.place_heading(heading_index);
                    }
                    index = chain_end;
                    offset = 0;
                    continue;
                }
                if self.blocks_on_page == 0 {
                    return Err((index, offset));
                }
                self.push_page();
                continue;
            }

            if !self.seed_for(index, offset) {
                return Err((index, offset));
            }
            let total = self.blocks[index].lines.len();
            let remaining_lines = total - offset;
            if remaining_lines <= self.remaining() {
                let piece = self.blocks[index].lines[offset..].to_vec();
                self.place_piece(index, &piece);
                index += 1;
                offset = 0;
                continue;
            }
            if total > self.height {
                // An entry taller than a page splits at line boundaries.
                let room = self.remaining();
                if room == 0 {
                    self.push_page();
                    continue;
                }
                let piece = self.blocks[index].lines[offset..offset + room].to_vec();
                self.place_piece(index, &piece);
                offset += room;
                self.push_page();
                continue;
            }
            if self.blocks_on_page == 0 {
                return Err((index, offset));
            }
            let block = &self.blocks[index];
            let seed_height = seed_lines(block, offset, self.titles[block.topic]).len();
            if seed_height + remaining_lines > self.height {
                return Err((index, offset));
            }
            self.push_page();
        }
        if !self.current.is_empty() || self.pages.is_empty() {
            self.pages.push(std::mem::take(&mut self.current));
        }
        Ok(())
    }
}
