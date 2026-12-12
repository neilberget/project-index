//! Interactive jumps only. The shell captures stdout, so all UI goes to stderr.
use super::{ask, lock_for, read_index, save, short, valid, Entry};
use std::io::{self, IsTerminal, Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::{env, fs};

const PICKS: &str = ".local/state/p/picks.tsv";
const MAX_PICKS: usize = 256;

pub fn choose(home: &Path, query: &str, choices: &mut [&Entry]) -> io::Result<Option<usize>> {
    // Promote only a current candidate. History never supplies a destination.
    let query = query.trim().to_lowercase();
    let history = read_index(&home.join(PICKS)).unwrap_or_default();
    if let Some(path) = history
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .find_map(|(q, path)| (q == query).then_some(Path::new(path)))
    {
        if let Some(i) = choices.iter().position(|e| e.path == path && path.is_dir()) {
            choices[..=i].rotate_right(1);
        }
    }

    if let Some(terminal) = Terminal::open() {
        return terminal.pick(home, choices);
    }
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

struct Terminal {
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
    fn open() -> Option<Self> {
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

    fn pick(&self, home: &Path, choices: &[&Entry]) -> io::Result<Option<usize>> {
        let count = choices.len();
        let rows = count.min(8).min(self.height - 1);
        let name_width = choices
            .iter()
            .map(|e| e.name.chars().count())
            .max()
            .unwrap()
            .min(self.width / 2);
        let number_width = count.to_string().len().max(2);
        let mut selected = 0usize;
        let mut first = 0usize;
        let mut digits = String::new();
        let mut input = io::stdin().lock();
        let mut out = io::stderr().lock();
        let clear = format!("\r\x1b[{rows}A\x1b[J");
        let mut frame = String::new();
        loop {
            first = first.clamp((selected + 1).saturating_sub(rows), selected);
            for (i, e) in choices.iter().enumerate().skip(first).take(rows) {
                let marker = if i == selected { ">" } else { " " };
                let line = format!(
                    "{marker} {:>number_width$}  {:<name_width$}  {}",
                    i + 1,
                    e.name,
                    short(home, &e.path)
                );
                if i == selected {
                    frame.push_str("\x1b[7m")
                }
                frame.push_str(clip(&line, self.width - 1));
                frame.push_str("\x1b[0m\r\n");
            }
            let prompt = if digits.is_empty() {
                format!(
                    "{}/{}  ↑↓ move  Enter open  Esc cancel",
                    selected + 1,
                    count
                )
            } else {
                format!("Pick {digits}  Enter open  Esc cancel")
            };
            frame.push_str(clip(&prompt, self.width - 1));
            out.write_all(frame.as_bytes())?;
            out.flush()?;

            // Clear and redraw in one write, without scrolling the shell.
            frame.clear();
            frame.push_str(&clear);
            let key = read_key(&mut input);
            if matches!(key, Ok(Key::Cancel | Key::Enter) | Err(_)) {
                out.write_all(clear.as_bytes())?;
                out.flush()?;
            }
            match key? {
                Key::Up => selected = (selected + count - 1) % count,
                Key::Down => selected = (selected + 1) % count,
                Key::Cancel => return Ok(None),
                Key::Enter if digits.is_empty() => return Ok(Some(selected)),
                Key::Enter => return Ok(number(&digits, count)),
                Key::Digit(c) => {
                    if digits.len() <= number_width {
                        digits.push(c);
                    }
                    if let Some(i) = number(&digits, count) {
                        selected = i
                    }
                    continue;
                }
                Key::Backspace => {
                    digits.pop();
                    selected = number(&digits, count).unwrap_or(0);
                    continue;
                }
                Key::Ignore => continue,
            }
            digits.clear();
        }
    }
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
    Digit(char),
    Backspace,
    Ignore,
}

fn read_key(input: &mut impl Read) -> io::Result<Key> {
    let mut b = [0u8; 1];
    while input.read(&mut b)? == 0 {}
    Ok(match b[0] {
        b'\r' | b'\n' => Key::Enter,
        3 | 4 | 26 | b'q' => Key::Cancel,
        8 | 127 => Key::Backspace,
        c @ b'0'..=b'9' => Key::Digit(c.into()),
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
