//! Interactive jumps only. The shell captures stdout, so all UI goes to stderr.
use super::{ask, lock_for, read_index, save, short, valid, Entry};
use std::collections::HashMap;
use std::io::{self, IsTerminal, Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::{env, fs};

pub(super) const PICKS: &str = ".local/state/p/picks.tsv";
const MAX_PICKS: usize = 256;

pub(super) const RECENT: &str = ".local/state/p/recent";
const MAX_RECENT: usize = 32;

// Called by the shell only after an interactive cd succeeds.
pub fn visited(home: &Path, path: &str) -> io::Result<()> {
    if !Path::new(path).is_absolute() || !valid(path) {
        return Err(super::invalid("invalid project path"));
    }
    let file = home.join(RECENT);
    fs::create_dir_all(file.parent().unwrap())?;
    let _lock = lock_for(&file)?;
    let old = read_index(&file)?;
    if old.lines().next() == Some(path) {
        return Ok(());
    }
    let mut updated = format!("{path}\n");
    for line in old
        .lines()
        .filter(|line| *line != path)
        .take(MAX_RECENT - 1)
    {
        updated.push_str(line);
        updated.push('\n');
    }
    save(&file, &updated)
}

fn recent<'a>(home: &Path, history: &str, entries: &'a [Entry]) -> Vec<&'a Entry> {
    // An alias should not take up a second recent slot. Prefer a described name.
    let mut indexed = HashMap::new();
    for entry in entries {
        let shortcut = indexed.entry(entry.path.as_path()).or_insert(entry);
        if shortcut.description.is_empty() && !entry.description.is_empty() {
            *shortcut = entry;
        }
    }
    let mut recent = Vec::new();
    let visits = read_index(&home.join(RECENT)).unwrap_or_default();
    // Seed the first launch from picks recorded by older versions.
    let previous = history
        .lines()
        .filter_map(|line| line.split_once('\t').map(|(_, p)| p));
    for path in visits.lines().chain(previous) {
        if let Some(entry) = indexed.remove(Path::new(path)) {
            if entry.path.is_dir() {
                recent.push(entry);
                if recent.len() == MAX_RECENT {
                    break;
                }
            }
        }
    }
    recent
}

fn promote(history: &str, query: &str, choices: &mut [&Entry]) {
    // Promote only a current candidate. History never supplies a destination.
    let query = query.trim().to_lowercase();
    if let Some(path) = history
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .find_map(|(q, path)| (q == query).then_some(Path::new(path)))
    {
        if let Some(i) = choices.iter().position(|e| e.path == path && path.is_dir()) {
            choices[..=i].rotate_right(1);
        }
    }
}

pub fn choose(home: &Path, query: &str, choices: &mut [&Entry]) -> io::Result<Option<usize>> {
    let history = read_index(&home.join(PICKS)).unwrap_or_default();
    promote(&history, query, choices);
    // Plain terminals still support the original numbered selection.
    for (i, entry) in choices.iter().enumerate() {
        eprintln!("{:3}  {}  {}", i + 1, entry.name, short(home, &entry.path));
    }
    let answer = ask("Number (Enter for 1, q cancels): ")?;
    Ok(if answer.is_empty() {
        Some(0)
    } else {
        number(&answer, choices.len())
    })
}

pub fn remember(home: &Path, query: &str, path: &Path) -> io::Result<()> {
    let query = query.trim().to_lowercase();
    if !valid(&query) {
        return Ok(());
    }
    let file = home.join(PICKS);
    fs::create_dir_all(file.parent().unwrap())?;
    // Re-read under the lock so concurrent shells keep each other's picks.
    let _lock = lock_for(&file)?;
    let old = read_index(&file)?;
    let mut updated = format!("{query}\t{}\n", path.display());
    for line in old
        .lines()
        .filter(|line| line.split_once('\t').is_some_and(|(q, _)| q != query))
        .take(MAX_PICKS - 1)
    {
        updated.push_str(line);
        updated.push('\n');
    }
    if old == updated {
        return Ok(());
    }
    save(&file, &updated)
}

fn number(input: &str, count: usize) -> Option<usize> {
    input
        .parse::<usize>()
        .ok()?
        .checked_sub(1)
        .filter(|&n| n < count)
}

fn stty(args: &[&str]) -> Option<String> {
    let output = Command::new("stty")
        .args(args)
        .stdin(Stdio::inherit())
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

pub struct Terminal {
    saved: String,
    height: usize,
    width: usize,
}

impl Drop for Terminal {
    fn drop(&mut self) {
        let _ = stty(&[&self.saved]);
    }
}

impl Terminal {
    pub fn open() -> Option<Self> {
        if env::var("TERM").as_deref() == Ok("dumb") || !io::stdin().is_terminal() {
            return None;
        }
        let size = stty(&["size"])?;
        let mut dims = size.split_whitespace();
        // Some pseudo-terminals report 0x0 until the first window resize.
        let height = match dims.next()?.parse().ok()? {
            0 => 24,
            n => n,
        };
        let width = match dims.next()?.parse().ok()? {
            0 => 80,
            n => n,
        };
        if height < 3 || width < 15 {
            return None;
        }
        let saved = stty(&["-g"])?;
        let terminal = Self {
            saved,
            height,
            width,
        };
        // Read Ctrl-C as a key so normal cancellation restores the terminal.
        // A 100ms timeout distinguishes a lone Esc from an arrow sequence.
        stty(&[
            "-icanon", "-echo", "-isig", "-ixon", "min", "0", "time", "1",
        ])?;
        Some(terminal)
    }

    pub fn search<'a>(
        self,
        home: &Path,
        entries: &'a [Entry],
        query: String,
        mut choices: Vec<&'a Entry>,
    ) -> io::Result<Option<(&'a Entry, String)>> {
        let history = read_index(&home.join(PICKS)).unwrap_or_default();
        let mut search = Search {
            entries,
            query,
            history,
            home,
            recent: None,
        };
        if choices.is_empty() {
            choices = search.results();
        } else {
            promote(&search.history, &search.query, &mut choices);
        }
        let selected = self.pick(home, &mut choices, &mut search)?;
        Ok(selected.map(|i| (choices[i], search.query)))
    }

    fn pick<'a>(
        &self,
        home: &Path,
        choices: &mut Vec<&'a Entry>,
        search: &mut Search<'a, '_>,
    ) -> io::Result<Option<usize>> {
        let mut numbered = !search.query.is_empty();
        let mut selected = 0usize;
        let mut first = 0usize;
        let mut digits = String::new();
        let mut input = io::stdin().lock();
        let mut out = io::stderr().lock();
        let mut frame = String::new();
        loop {
            let count = choices.len();
            let detail = self.height >= 5
                && choices
                    .get(selected)
                    .is_some_and(|e| !e.description.is_empty());
            let rows = count.min(8).min(self.height - 2 - usize::from(detail));
            // Moving off a described row can make the viewport one row taller.
            first = first.clamp(
                (selected + 1).saturating_sub(rows.max(1)),
                selected.min(count - rows),
            );
            let visible = &choices[first..first + rows];
            let name_width = visible
                .iter()
                .map(|e| e.name.chars().count())
                .max()
                .unwrap_or(0)
                .min(self.width / 2);
            let number_width = count.to_string().len().max(2);
            for (offset, e) in visible.iter().enumerate() {
                let i = first + offset;
                let marker = if i == selected { ">" } else { " " };
                let line = format!(
                    "{marker} {:>number_width$}  {:<name_width$}  {}",
                    i + 1,
                    e.name,
                    if e.description.is_empty() {
                        short(home, &e.path)
                    } else {
                        e.description.clone()
                    }
                );
                if i == selected {
                    frame.push_str("\x1b[7m")
                }
                frame.push_str(clip(&line, self.width - 1));
                frame.push_str("\x1b[0m\r\n");
            }
            if detail {
                frame.push_str(clip(&short(home, &choices[selected].path), self.width - 1));
                frame.push_str("\r\n");
            }
            let prompt = if count == 0 {
                "No matches  Backspace to edit  Esc cancel".to_owned()
            } else if digits.is_empty() {
                format!(
                    "{}/{}  ↑↓ move  Enter open  Esc cancel",
                    selected + 1,
                    count
                )
            } else {
                format!("Pick {digits}  Enter open  Esc cancel")
            };
            frame.push_str(clip(&prompt, self.width - 1));
            frame.push_str("\r\nSearch > ");
            frame.push_str(tail(&search.query, self.width - 10));
            out.write_all(frame.as_bytes())?;
            out.flush()?;

            // Clear exactly the previous frame, even as the result count changes.
            frame.clear();
            frame.push_str(&format!("\r\x1b[{}A\x1b[J", rows + 1 + usize::from(detail)));
            let key = match read_key(&mut input) {
                Ok(Key::Enter) if count == 0 => continue,
                other => other,
            };
            if matches!(key, Ok(Key::Cancel | Key::Enter) | Err(_)) {
                out.write_all(frame.as_bytes())?;
                out.flush()?;
            }
            match key? {
                Key::Up if count > 0 => selected = (selected + count - 1) % count,
                Key::Down if count > 0 => selected = (selected + 1) % count,
                Key::Cancel => return Ok(None),
                Key::Enter if digits.is_empty() => return Ok(Some(selected)),
                Key::Enter => return Ok(number(&digits, count)),
                Key::Char(c) if numbered && c.is_ascii_digit() => {
                    if digits.len() <= number_width {
                        digits.push(c)
                    }
                    if let Some(i) = number(&digits, count) {
                        selected = i
                    }
                    continue;
                }
                Key::Backspace if !digits.is_empty() => {
                    digits.pop();
                    selected = number(&digits, count).unwrap_or(0);
                    continue;
                }
                edit => {
                    match edit {
                        Key::Char(c) => search.query.push(c),
                        Key::Backspace => {
                            search.query.pop();
                        }
                        Key::Clear => search.query.clear(),
                        _ => continue,
                    }
                    numbered = false;
                    *choices = search.results();
                    selected = 0;
                    first = 0;
                }
            }
            digits.clear();
        }
    }
}

struct Search<'a, 'h> {
    home: &'h Path,
    recent: Option<Vec<&'a Entry>>,
    entries: &'a [Entry],
    query: String,
    history: String,
}

impl<'a> Search<'a, '_> {
    fn results(&mut self) -> Vec<&'a Entry> {
        let query = self.query.trim();
        let mut choices: Vec<_> = super::matches(self.entries, query)
            .into_iter()
            .map(|(_, entry)| entry)
            .collect();
        if query.is_empty() {
            let recent = self
                .recent
                .get_or_insert_with(|| recent(self.home, &self.history, self.entries));
            for (front, entry) in recent.iter().enumerate() {
                if let Some(i) = choices[front..].iter().position(|e| e.name == entry.name) {
                    choices[front..=front + i].rotate_right(1);
                }
            }
        } else {
            promote(&self.history, query, &mut choices);
        }
        choices
    }
}

// Keep the end of a long query visible next to the cursor.
fn tail(s: &str, mut columns: usize) -> &str {
    for (i, ch) in s.char_indices().rev() {
        let width = if ch.is_ascii() { 1 } else { 2 };
        if width > columns {
            return &s[i + ch.len_utf8()..];
        }
        columns -= width;
    }
    s
}

// Reserve two columns for non-ASCII glyphs so wide text cannot wrap the menu.
fn clip(s: &str, mut columns: usize) -> &str {
    for (i, ch) in s.char_indices() {
        let width = if ch.is_ascii() { 1 } else { 2 };
        if width > columns {
            return &s[..i];
        }
        columns -= width;
    }
    s
}

enum Key {
    Up,
    Down,
    Enter,
    Cancel,
    Char(char),
    Clear,
    Backspace,
    Ignore,
}

fn read_key(input: &mut impl Read) -> io::Result<Key> {
    let mut b = [0u8; 1];
    while input.read(&mut b)? == 0 {}
    Ok(match b[0] {
        b'\r' | b'\n' => Key::Enter,
        3 | 4 | 26 => Key::Cancel,
        21 => Key::Clear,
        8 | 127 => Key::Backspace,
        c @ 32..=126 => Key::Char(c.into()),
        c @ 0xc2..=0xf4 => {
            let mut bytes = [c; 4];
            let len = c.leading_ones() as usize;
            for dst in &mut bytes[1..len] {
                if input.read(std::slice::from_mut(dst))? == 0 {
                    return Ok(Key::Ignore);
                }
            }
            match std::str::from_utf8(&bytes[..len])
                .ok()
                .and_then(|s| s.chars().next())
            {
                Some(ch) if !ch.is_control() => Key::Char(ch),
                _ => Key::Ignore,
            }
        }
        27 => {
            if input.read(&mut b)? == 0 || !matches!(b[0], b'[' | b'O') {
                return Ok(Key::Cancel);
            }
            if input.read(&mut b)? == 0 {
                return Ok(Key::Cancel);
            }
            match b[0] {
                b'A' => Key::Up,
                b'B' => Key::Down,
                _ => Key::Ignore,
            }
        }
        _ => Key::Ignore,
    })
}
