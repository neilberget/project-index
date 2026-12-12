//! Interactive jumps only. The shell captures stdout, so all UI goes to stderr.
use super::{ask, lock_for, read_index, save, short, valid, Entry};
use std::collections::HashMap;
use std::io::{self, IsTerminal, Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::{env, fs};

mod view;
use view::View;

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

#[derive(Clone, Copy, PartialEq, Eq)]
struct Size {
    height: usize,
    width: usize,
}

impl Size {
    fn usable(self) -> bool {
        self.height >= 3 && self.width >= 15
    }

    fn initial() -> Option<Self> {
        let mut size = window_size().or_else(|| {
            let text = stty(&["size"])?;
            let mut dims = text.split_whitespace();
            Some(Size {
                height: dims.next()?.parse().ok()?,
                width: dims.next()?.parse().ok()?,
            })
        })?;
        // Some pseudo-terminals report 0x0 until the first window resize.
        if size.height == 0 {
            size.height = 24;
        }
        if size.width == 0 {
            size.width = 80;
        }
        size.usable().then_some(size)
    }
}

// Check the tty on the existing input timeout. No child process per poll, and
// this works even when the shell capturing stdout receives SIGWINCH alone.
fn window_size() -> Option<Size> {
    use std::ffi::c_int;
    use std::os::fd::AsRawFd;

    #[cfg(all(target_os = "linux", target_env = "musl"))]
    type Request = c_int;
    #[cfg(not(all(target_os = "linux", target_env = "musl")))]
    type Request = std::ffi::c_ulong;
    unsafe extern "C" {
        fn ioctl(fd: c_int, request: Request, ...) -> c_int;
    }
    let tiocgwinsz: Request = match (env::consts::OS, env::consts::ARCH) {
        ("macos" | "freebsd" | "openbsd" | "netbsd" | "dragonfly", _)
        | ("linux", "powerpc" | "powerpc64" | "mips" | "mips64" | "sparc" | "sparc64") => {
            0x40087468
        }
        ("linux", _) => 0x5413,
        _ => return None,
    };
    let mut size = [0u16; 4];
    // SAFETY: TIOCGWINSZ writes a struct winsize (four unsigned shorts:
    // rows, columns, x pixels, y pixels) into this live, aligned buffer.
    let result = unsafe { ioctl(io::stdin().as_raw_fd(), tiocgwinsz, size.as_mut_ptr()) };
    (result == 0).then_some(Size {
        height: size[0] as usize,
        width: size[1] as usize,
    })
}

pub struct Terminal {
    saved: String,
    size: Size,
}

impl Drop for Terminal {
    fn drop(&mut self) {
        let _ = io::stderr().write_all(b"\x1b[?1049l");
        let _ = stty(&[&self.saved]);
    }
}

impl Terminal {
    pub fn open() -> Option<Self> {
        if env::var("TERM").as_deref() == Ok("dumb") || !io::stdin().is_terminal() {
            return None;
        }
        let size = Size::initial()?;
        let saved = stty(&["-g"])?;
        // Read Ctrl-C as a key so normal cancellation restores the terminal.
        // A 100ms timeout distinguishes a lone Esc from an arrow sequence.
        stty(&[
            "-icanon", "-echo", "-isig", "-ixon", "min", "0", "time", "1",
        ])?;
        // On the normal screen a narrower pane can reflow the old list into
        // scrollback, where cursor movement can no longer erase it.
        let terminal = Self { saved, size };
        io::stderr().write_all(b"\x1b[?1049h").ok()?;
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
        let selected = self.pick(&mut choices, &mut search)?;
        Ok(selected.map(|i| (choices[i], search.query)))
    }

    fn pick<'a>(
        &self,
        choices: &mut Vec<&'a Entry>,
        search: &mut Search<'a, '_>,
    ) -> io::Result<Option<usize>> {
        let mut numbered = !search.query.is_empty();
        let mut selected = 0usize;
        let mut size = self.size;
        let mut view = View::new(size, search.entries);
        view.update(choices, search);
        let mut digits = String::new();
        let mut input = io::stdin().lock();
        let mut out = io::stderr().lock();
        let mut frame = String::new();
        loop {
            frame.clear();
            frame.push_str("\x1b[H\x1b[J");
            let count = choices.len();
            if size.usable() {
                view.draw(&mut frame, choices, selected, search, &digits);
            } else {
                frame.extend("Resize pane".chars().take(size.width - 1));
            }
            out.write_all(frame.as_bytes())?;
            out.flush()?;

            let key = loop {
                let key = read_key(&mut input)?;
                if let Some(new) =
                    window_size().filter(|s| s.width > 0 && s.height > 0 && *s != size)
                {
                    size = new;
                    if size.usable() {
                        view.resize(size, choices, search.home);
                    }
                    break key;
                }
                if !matches!(key, Key::Idle) {
                    break key;
                }
            };
            match key {
                Key::Cancel => return Ok(None),
                Key::Idle => continue,
                _ if !size.usable() => continue,
                Key::Up if count > 0 => selected = (selected + count - 1) % count,
                Key::Down if count > 0 => selected = (selected + 1) % count,
                Key::Group { back } if count > 0 => {
                    selected = view.jump_group(selected, back);
                }
                Key::Enter if count == 0 => continue,
                Key::Enter if digits.is_empty() => return Ok(Some(selected)),
                Key::Enter => return Ok(number(&digits, count)),
                Key::Char(c) if numbered && c.is_ascii_digit() => {
                    if digits.len() <= count.to_string().len().max(2) {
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
                    view.update(choices, search);
                }
            }
            digits.clear();
        }
    }
}

fn group(entry: &Entry) -> &str {
    entry.name.split_once('/').map_or("", |(prefix, _)| prefix)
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
            // Keep the recent prefix intact and collect ungrouped shortcuts
            // together. The stable sort retains alphabetical order per group.
            choices[recent.len()..].sort_by_key(|entry| group(entry));
        } else {
            promote(&self.history, query, &mut choices);
        }
        choices
    }
}

enum Key {
    Idle,
    Up,
    Down,
    Group { back: bool },
    Enter,
    Cancel,
    Char(char),
    Clear,
    Backspace,
    Ignore,
}

fn read_key(input: &mut impl Read) -> io::Result<Key> {
    let mut b = [0u8; 1];
    if input.read(&mut b)? == 0 {
        return Ok(Key::Idle);
    }
    Ok(match b[0] {
        b'\r' | b'\n' => Key::Enter,
        3 | 4 | 26 => Key::Cancel,
        b'\t' => Key::Group { back: false },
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
                b'Z' => Key::Group { back: true },
                _ => Key::Ignore,
            }
        }
        _ => Key::Ignore,
    })
}
