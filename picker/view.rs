//! Picker layout. All indices refer to projects, never to heading lines.
use super::{group, short, Entry, Search, Size};
use std::fmt::Write;
use std::path::Path;
use std::{env, ops::Range};

const RESET: &str = "\x1b[0m";
const DIM: &str = "\x1b[2m";
const BOLD: &str = "\x1b[1m";
const CYAN: &str = "\x1b[36m";
const GOLD: &str = "\x1b[33m";
const GROUPS: [&str; 5] = ["\x1b[34m", CYAN, "\x1b[35m", "\x1b[32m", "\x1b[31m"];

struct Section<'a> {
    start: usize,
    label: &'a str,
    accent: &'static str,
}

pub(super) struct View<'a> {
    width: usize,
    height: usize,
    color: bool,
    highlight: &'static str,
    groups: Vec<&'a str>,
    sections: Vec<Section<'a>>,
    first: usize,
    numbers: usize,
    name: usize,
    path: usize,
    description: usize,
}

impl<'a> View<'a> {
    pub fn new(term: Size, entries: &'a [Entry]) -> Self {
        // Assign colors from the full index, so filtering and recency don't
        // change the color of a prefix.
        let mut groups: Vec<_> = entries
            .iter()
            .map(group)
            .filter(|g| !g.is_empty())
            .collect();
        groups.sort_unstable();
        groups.dedup();
        let color = env::var_os("NO_COLOR").is_none_or(|v| v.is_empty());
        let highlight = if color && env::var("TERM").is_ok_and(|t| t.contains("256color")) {
            "\x1b[38;5;231;48;5;24m"
        } else {
            "\x1b[7m"
        };
        Self {
            width: term.width - 1, // leave the last cell free to prevent wrapping
            height: term.height,
            color,
            highlight,
            groups,
            sections: Vec::new(),
            first: 0,
            numbers: 0,
            name: 0,
            path: 0,
            description: 0,
        }
    }

    fn accent(&self, style: &'static str) -> &'static str {
        if self.color {
            style
        } else {
            ""
        }
    }

    fn group_color(&self, name: &str) -> &'static str {
        self.groups
            .binary_search(&name)
            .map_or("", |i| GROUPS[i % GROUPS.len()])
    }

    pub fn update(&mut self, choices: &[&'a Entry], search: &Search<'a, '_>) {
        self.first = 0;
        self.sections.clear();
        if !search.query.trim().is_empty() {
            self.sections.push(Section {
                start: 0,
                label: "Matches",
                accent: CYAN,
            });
        } else {
            let mut start = search.recent.as_ref().map_or(0, Vec::len);
            if start > 0 {
                self.sections.push(Section {
                    start: 0,
                    label: "Recent",
                    accent: GOLD,
                });
            }
            for chunk in choices[start..].chunk_by(|a, b| group(a) == group(b)) {
                let prefix = group(chunk[0]);
                self.sections.push(Section {
                    start,
                    label: if prefix.is_empty() {
                        "Ungrouped"
                    } else {
                        prefix
                    },
                    accent: self.group_color(prefix),
                });
                start += chunk.len();
            }
        }

        self.measure(choices, search.home);
    }

    pub fn resize(&mut self, size: Size, choices: &[&Entry], home: &Path) {
        self.height = size.height;
        if self.width != size.width - 1 {
            self.width = size.width - 1;
            self.measure(choices, home);
        }
    }

    // Measure the entire result set once, so columns stay put on scroll.
    fn measure(&mut self, choices: &[&Entry], home: &Path) {
        self.numbers = choices.len().to_string().len().max(2);
        let space = self.width.saturating_sub(self.numbers + 4);
        let longest = choices.iter().map(|e| cells(&e.name)).max().unwrap_or(0);
        self.name = longest.min((space / 3).clamp(24, 30).min(space));
        let rest = space.saturating_sub(self.name + 2);
        self.path = 0;
        self.description = rest;
        if rest < 18 {
            self.name = space;
            self.description = 0;
        } else if rest >= 68 && choices.iter().any(|e| !e.description.is_empty()) {
            let longest_path = choices
                .iter()
                .map(|e| cells(&short(home, &e.path)))
                .max()
                .unwrap();
            let longest_desc = choices.iter().map(|e| cells(&e.description)).max().unwrap();
            // Split extra space between paths and descriptions. Return unused
            // space to the other columns when one column fits in full.
            let remaining = rest - 2;
            self.path =
                longest_path.min((remaining * 2 / 5).max(remaining.saturating_sub(longest_desc)));
            let spare = (remaining - self.path).saturating_sub(longest_desc);
            self.name += spare.min(longest - self.name);
            self.description = space - self.name - self.path - 4;
        }
    }

    fn section(&self, index: usize) -> usize {
        self.sections.partition_point(|s| s.start <= index) - 1
    }

    pub fn jump_group(&mut self, selected: usize, back: bool) -> usize {
        let n = self.sections.len();
        if n < 2 {
            return selected;
        }
        let step = if back { n - 1 } else { 1 };
        let next = (self.section(selected) + step) % n;
        self.first = self.sections[next].start;
        self.first
    }

    // Repeat the current section's heading at the top when scrolling. Count
    // the heading and its first visible project together so neither is orphaned.
    fn window(
        &mut self,
        selected: usize,
        count: usize,
        budget: usize,
        headings: bool,
    ) -> Range<usize> {
        let lines = |a, b| {
            b - a
                + if headings {
                    1 + self.section(b - 1) - self.section(a)
                } else {
                    0
                }
        };
        let mut end = selected + 1;
        let mut start = self.first.clamp(end.saturating_sub(budget), selected);
        while lines(start, end) > budget {
            start += 1;
        }
        while end < count && lines(start, end + 1) <= budget {
            end += 1;
        }
        while start > 0 && lines(start - 1, end) <= budget {
            start -= 1;
        }
        self.first = start;
        start..end
    }

    fn heading(&self, out: &mut String, index: usize, count: usize) {
        let i = self.section(index);
        let section = &self.sections[i];
        let end = self.sections.get(i + 1).map_or(count, |s| s.start);
        let total = format!("({})", end - section.start);
        let left = "─".repeat(self.numbers + 2);
        let room = self.width.saturating_sub(self.numbers + 6 + total.len());
        let label = field(section.label, room, false);
        let right = "─".repeat(room.saturating_sub(cells(label.trim_end())));
        let color = self.accent(section.accent);
        write!(
            out,
            "{color} {left} {BOLD}{}{RESET} {DIM}{total} {right}{RESET}\r\n",
            label.trim_end()
        )
        .unwrap();
    }

    fn row(&self, out: &mut String, e: &Entry, path: &str, index: usize, active: bool) {
        let name = field(&e.name, self.name, false);
        let number = format!("{:>width$}", index + 1, width = self.numbers);
        if active {
            write!(out, "{}{BOLD}▸ {number}  {name}\x1b[22m", self.highlight).unwrap();
        } else {
            write!(out, "  {DIM}{number}{RESET}  ").unwrap();
            if let Some((prefix, leaf)) = name.split_once('/') {
                let color = self.accent(self.group_color(prefix));
                write!(out, "{color}{prefix}/{RESET}{leaf}").unwrap();
            } else {
                out.push_str(&name);
            }
        }
        let path_width = self.path_width(e);
        if path_width > 0 {
            let muted = if active { "" } else { DIM };
            write!(out, "  {muted}{}\x1b[22m", field(path, path_width, true)).unwrap();
        }
        if self.description > 0 && (self.path > 0 || !e.description.is_empty()) {
            let (first, rest) = if active {
                self.wrap(e)
            } else {
                (e.description.as_str(), "")
            };
            write!(out, "  {}", field(first, self.description, false)).unwrap();
            if !rest.is_empty() {
                let indent = " ".repeat(self.width - self.description);
                write!(out, "\r\n{indent}{}", field(rest, self.description, false)).unwrap();
            }
        }
        out.push_str("\x1b[0m\r\n");
    }

    fn path_width(&self, e: &Entry) -> usize {
        if self.path == 0 && e.description.is_empty() {
            self.description
        } else {
            self.path
        }
    }

    // Give the selected description a second line in taller panes.
    fn wrap<'e>(&self, e: &'e Entry) -> (&'e str, &'e str) {
        let text = e.description.as_str();
        if self.height >= 12 && self.description > 0 && cells(text) > self.description {
            let line = head(text, self.description);
            let end = if text[line.len()..].starts_with(' ') {
                line.len()
            } else {
                line.rfind(' ').filter(|&i| i > 0).unwrap_or(line.len())
            };
            return (&text[..end], text[end..].trim_start());
        }
        (text, "")
    }

    pub fn draw(
        &mut self,
        out: &mut String,
        choices: &[&Entry],
        selected: usize,
        search: &Search,
        digits: &str,
    ) {
        let count = choices.len();
        let cyan = self.accent(CYAN);
        if let Some(entry) = choices.get(selected) {
            let path = short(search.home, &entry.path);
            let detail = self.height >= 7 && cells(&path) > self.path_width(entry);
            let summary =
                self.height >= 9 && self.description == 0 && !entry.description.is_empty();
            let wrapped = !self.wrap(entry).1.is_empty();
            let budget = self.height - 2 - usize::from(detail) - usize::from(summary || wrapped);
            let headings = self.height >= 7 && self.width >= 26;
            let visible = self.window(selected, count, budget, headings);
            for i in visible {
                if headings && (i == self.first || i == self.sections[self.section(i)].start) {
                    self.heading(out, i, count);
                }
                let e = choices[i];
                self.row(out, e, &short(search.home, &e.path), i, i == selected);
            }
            if summary {
                let text = field(&entry.description, self.width - 2, false);
                write!(out, "  {}\r\n", text.trim_end()).unwrap();
            }
            if detail {
                let path = field(&path, self.width - 5, true);
                write!(out, "  {cyan}↳{RESET}  {}\r\n", path.trim_end()).unwrap();
            }
        }
        let status = if count == 0 {
            "No matches".to_owned()
        } else if digits.is_empty() {
            format!("{}/{}", selected + 1, count)
        } else {
            format!("Pick {digits}")
        };
        let mut used = 2 + status.len();
        write!(out, "  {BOLD}{status}{RESET}").unwrap();
        let mut hint = |key: &str, action: &str| {
            let len = 4 + key.chars().count() + action.len();
            if used + len <= self.width {
                write!(out, "   {cyan}{key}{RESET} {DIM}{action}{RESET}").unwrap();
                used += len;
            }
        };
        if count == 0 {
            hint("Backspace", "edit");
        } else {
            hint("↑↓", "move");
            hint("Enter", "open");
        }
        hint("Esc", "cancel");
        if self.sections.len() > 1 {
            hint("Tab", "group");
        }
        if !search.query.is_empty() {
            hint("Ctrl+U", "clear");
        }
        let query = tail(&search.query, self.width - 11);
        write!(out, "\r\n  {cyan}{BOLD}Search > {query}{RESET}").unwrap();
    }
}

// Reserve two cells for non-ASCII input so wide text can't wrap the frame.
fn width(c: char) -> usize {
    if c.is_ascii() {
        1
    } else {
        2
    }
}

fn cells(s: &str) -> usize {
    s.chars().map(width).sum()
}

fn tail(s: &str, mut room: usize) -> &str {
    for (i, ch) in s.char_indices().rev() {
        if width(ch) > room {
            return &s[i + ch.len_utf8()..];
        }
        room -= width(ch);
    }
    s
}

fn head(s: &str, mut room: usize) -> &str {
    for (i, ch) in s.char_indices() {
        if width(ch) > room {
            return &s[..i];
        }
        room -= width(ch);
    }
    s
}

fn field(s: &str, room: usize, keep_end: bool) -> String {
    if room == 0 {
        return String::new();
    }
    let len = cells(s);
    if len <= room {
        return format!("{s}{}", " ".repeat(room - len));
    }
    if keep_end {
        let end = tail(s, room - 1);
        let end = end
            .find('/')
            .filter(|&i| i < room / 3)
            .map_or(end, |i| &end[i..]);
        return format!("…{end}{}", " ".repeat(room - 1 - cells(end)));
    }
    let prefix = head(s, room - 1);
    format!("{prefix}…{}", " ".repeat(room - 1 - cells(prefix)))
}
