//! Build with cargo build --release. Requires Rust 1.89+ for File::lock.
mod doctor;
mod new;
mod picker;
mod setup;

use std::collections::HashSet;
use std::env;
use std::fs::{self, OpenOptions};
use std::io::{self, IsTerminal, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const HELP: &str = "\
p — project shortcuts for Fish, Zsh and scripts

  p river atl              Jump by name, prefix, initials or letters in order
  p                        Search all projects as you type (list all in scripts)
  p find [words] [--json]  Show matching names, paths and descriptions (also ls, list)
  p path <words>           Print one absolute directory, never prompt
  p add                    Register this directory by its folder name
  p add <name> [dir]       Add a shortcut, defaulting to this directory
  p add ./some-project     Register a directory by its folder name
  p register DIR [NAME]    Ensure a shortcut exists for a project, print name and path
  p new <name>             Create a project folder where it likely belongs and jump to it
  p new <name> --in <dir>  Create it in that group or folder without asking
  p describe NAME [TEXT]   Read or change a description (empty text clears it)
  p rm <name>              Forget an exact name, leaving the directory alone
  p scan [--dry-run]       Discover new projects under the local project roots
  p check                  Check every indexed directory
  p doctor [--verbose|--json]  Audit shortcuts, scan roots and history without writing
  p init fish|zsh          Print the shell function to load from your shell config
  p skill install [agent]  Install the coding-agent skill for codex, claude or both
  p --version              Print the version

~/.projects holds tab-separated names, directories and optional descriptions.
Use --desc 'Short description' with add or register to search by purpose.
Bare p shows recent jumps first. Tab and Shift+Tab move between groups.
Type to filter. Use ↑/↓ to move, Enter to open, Esc to cancel, Ctrl+U to clear.
With a query argument, numbers select rows until you edit the search.
Your last pick for each query is highlighted first next time.
For agents use p path QUERY. It exits 1 for missing, 2 for ambiguous or invalid.
The standalone executable also prints the directory for p QUERY.";

const HEADER: &str =
    "# name<TAB>directory[<TAB>description]    |    p --help    |    p add NAME [DIR]    |    p find QUERY\n";
const COMMANDS: &[&str] = &[
    "add", "register", "new", "describe", "rm", "path", "check", "doctor", "find", "ls", "list",
    "scan", "help", "init", "skill",
];
const VERSION: &str = match option_env!("CARGO_PKG_VERSION") {
    Some(v) => v,
    None => "dev",
};

#[derive(Debug, PartialEq, Eq)]
struct Entry {
    name: String,
    path: PathBuf,
    description: String,
}

impl Entry {
    fn new(name: String, path: PathBuf) -> Self {
        Self {
            name,
            path,
            description: String::new(),
        }
    }

    fn row(&self, home: &Path) -> String {
        let mut row = format!("{}\t{}", self.name, short(home, &self.path));
        if !self.description.is_empty() {
            row.push('\t');
            row.push_str(&self.description);
        }
        row
    }
}

fn invalid(msg: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, msg.into())
}

fn expand(home: &Path, value: &str) -> PathBuf {
    let p = Path::new(value);
    match p.strip_prefix("~") {
        Ok(rel) => home.join(rel),
        Err(_) => p.to_owned(),
    }
}

fn short(home: &Path, path: &Path) -> String {
    match path.strip_prefix(home) {
        Ok(rel) => Path::new("~").join(rel).display().to_string(),
        Err(_) => path.display().to_string(),
    }
}

fn valid(s: &str) -> bool {
    !s.is_empty() && !s.chars().any(char::is_control)
}

// Normal commands fail on the first bad row. Doctor can report them all.
fn index_rows<'a>(home: &'a Path, text: &'a str) -> impl Iterator<Item = io::Result<Entry>> + 'a {
    let mut seen = HashSet::new();
    text.lines().enumerate().filter_map(move |(i, line)| {
        if line.starts_with('#') || line.trim().is_empty() {
            return None;
        }
        let (name, value) = line.split_once('\t').unwrap_or_default();
        let (value, description) = value.split_once('\t').unwrap_or((value, ""));
        let path = expand(home, value);
        if !valid(name)
            || !valid(value)
            || description.chars().any(char::is_control)
            || !path.is_absolute()
        {
            return Some(Err(invalid(format!(
                "invalid ~/.projects line {}. Expected name<TAB>path[<TAB>description]",
                i + 1
            ))));
        }
        if !seen.insert(name.to_lowercase()) {
            return Some(Err(invalid(format!(
                "duplicate shortcut {name:?} on ~/.projects line {}",
                i + 1
            ))));
        }
        Some(Ok(Entry {
            name: name.into(),
            path,
            description: description.to_owned(),
        }))
    })
}

fn parse(home: &Path, text: &str) -> io::Result<Vec<Entry>> {
    index_rows(home, text).collect()
}

fn key(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

fn leaf(name: &str) -> &str {
    name.rsplit('/').next().unwrap()
}

// Only choose a directory automatically when the best tier has one destination.
fn rank(query: &str, q: &str, name: &str) -> Option<u8> {
    let base = leaf(name);
    if query.is_empty() || query.eq_ignore_ascii_case(name) {
        return Some(0);
    }
    if query.eq_ignore_ascii_case(base) {
        return Some(1);
    }
    if q.is_empty() {
        return None;
    }
    let mut target = key(base);
    if target == q {
        return Some(2);
    }
    if target.starts_with(q) {
        return Some(3);
    }
    if let Some((group, _)) = name.split_once('/') {
        if q.starts_with(&key(group)) {
            target = key(name);
            if target == q {
                return Some(2);
            }
            if target.starts_with(q) {
                return Some(4);
            }
        }
    }
    let initials = base
        .split(|c: char| !c.is_alphanumeric())
        .filter_map(|s| s.chars().next());
    if initials.flat_map(char::to_lowercase).eq(q.chars()) {
        return Some(5);
    }
    if target.contains(q) {
        return Some(6);
    }
    let starts_here = target.starts_with(q.chars().next()?);
    let mut letters = target.chars();
    q.chars()
        .all(|c| letters.any(|x| x == c))
        .then_some(if starts_here { 8 } else { 9 })
}

fn matches<'a>(entries: &'a [Entry], query: &str) -> Vec<(u8, &'a Entry)> {
    let q = key(query);
    let lower = query.to_lowercase();
    let words: Vec<_> = lower.split_whitespace().collect();
    let mut found: Vec<_> = entries
        .iter()
        .filter_map(|e| {
            let by_name = rank(query, &q, &e.name);
            if by_name.is_none_or(|score| score > 7)
                && !e.description.is_empty()
                && !words.is_empty()
            {
                let description = e.description.to_lowercase();
                if words.iter().all(|word| description.contains(word)) {
                    return Some((7, e));
                }
            }
            by_name.map(|score| (score, e))
        })
        .collect();
    found.sort_unstable_by_key(|(score, e)| {
        (
            *score,
            if query.is_empty() {
                0
            } else {
                leaf(&e.name).len()
            },
            &e.name,
        )
    });
    found
}

// Names and paths are validated at input, so they contain no control characters.
fn quoted(value: &str) -> String {
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
}

fn list(entries: &[Entry], args: &[String]) -> io::Result<u8> {
    let json = args.iter().any(|s| s == "--json");
    let query = args
        .iter()
        .filter(|s| *s != "--json")
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(" ");
    let found = matches(entries, &query);
    let show_description = io::stdout().is_terminal();
    let mut out = io::BufWriter::new(io::stdout().lock());
    if json {
        write!(out, "[")?
    }
    for (i, (_, e)) in found.iter().enumerate() {
        if json {
            if i != 0 {
                write!(out, ",")?
            }
            write!(
                out,
                "{{\"name\":{},\"path\":{},\"description\":{}}}",
                quoted(&e.name),
                quoted(&e.path.to_string_lossy()),
                quoted(&e.description)
            )?;
        } else {
            write!(out, "{}\t{}", e.name, e.path.display())?;
            if show_description && !e.description.is_empty() {
                write!(out, "\t{}", e.description)?;
            }
            writeln!(out)?;
        }
    }
    if json {
        writeln!(out, "]")?
    }
    out.flush()?;
    Ok(u8::from(found.is_empty()))
}

fn ask(prompt: &str) -> io::Result<String> {
    eprint!("{prompt}");
    let mut answer = String::new();
    io::stdin().read_line(&mut answer)?;
    Ok(answer.trim().to_string())
}

fn lookup(home: &Path, entries: &[Entry], mut query: String, prompt: bool) -> io::Result<u8> {
    if query.is_empty() {
        if !prompt {
            return Err(invalid("usage: p path QUERY"));
        }
        if entries.is_empty() {
            eprintln!("p: no indexed projects. Try p add or p scan.");
            return Ok(1);
        }
        if let Some(terminal) = picker::Terminal::open() {
            return match terminal.search(home, entries, String::new(), Vec::new())? {
                Some((entry, query)) => jump(home, &entry.path, Some(&query)),
                None => Ok(1),
            };
        }
        query = ask("Project? ")?;
        if query.is_empty() {
            return Ok(1);
        }
    }
    let found = matches(entries, &query);
    let Some((best, _)) = found.first() else {
        eprintln!("p: no project matching {query:?}. Try p find or p scan.");
        return Ok(1);
    };
    let mut seen = HashSet::new();
    let mut choices: Vec<_> = found
        .iter()
        .take_while(|(score, _)| score == best)
        .filter_map(|(_, e)| seen.insert(&e.path).then_some(*e))
        .collect();
    if choices.len() > 1 && !prompt {
        for (i, e) in choices.iter().enumerate() {
            eprintln!("{:3}  {}  {}", i + 1, e.name, short(home, &e.path));
        }
        return Err(invalid("ambiguous project. Use a name from the list."));
    }
    let selected = if choices.len() == 1 {
        0
    } else if let Some(terminal) = picker::Terminal::open() {
        return match terminal.search(home, entries, query, choices)? {
            Some((entry, query)) => jump(home, &entry.path, Some(&query)),
            None => Ok(1),
        };
    } else {
        let Some(index) = picker::choose(home, &query, &mut choices)? else {
            return Ok(1);
        };
        index
    };
    jump(
        home,
        &choices[selected].path,
        (choices.len() > 1).then_some(query.as_str()),
    )
}

fn jump(home: &Path, path: &Path, remember: Option<&str>) -> io::Result<u8> {
    if !path.is_dir() {
        eprintln!("p: missing directory: {}", path.display());
        return Ok(1);
    }
    if let Some(query) = remember {
        if let Err(err) = picker::remember(home, query, path) {
            eprintln!("p: could not remember this choice: {err}");
        }
    }
    println!("{}", path.display());
    Ok(0)
}

fn slug(path: &Path) -> io::Result<String> {
    let base = path
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or_else(|| invalid("specify a project name"))?;
    Ok(base
        .split_whitespace()
        .collect::<Vec<_>>()
        .join("-")
        .to_lowercase())
}

const DEFAULT_ROOTS: &str = "personal\t~/Projects\ncode\t~/Code\nsrc\t~/src\n";

struct Root {
    group: String,
    path: PathBuf,
    skip: Vec<String>,
    marker: Option<String>,
}

const ROOTS_FILE: &str = ".config/p/roots.tsv";

fn roots(home: &Path) -> io::Result<Vec<Root>> {
    let text = match fs::read_to_string(home.join(ROOTS_FILE)) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => DEFAULT_ROOTS.to_owned(),
        result => result?,
    };
    let mut roots = Vec::new();
    for (i, line) in text.lines().enumerate() {
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        let mut fields = line.split('\t');
        let group = fields.next().unwrap();
        let raw_path = fields.next().unwrap_or_default();
        let path = expand(home, raw_path);
        let skip = fields
            .next()
            .unwrap_or_default()
            .split(',')
            .map(String::from)
            .collect();
        let marker = fields.next().filter(|s| !s.is_empty()).map(String::from);
        if !path.is_absolute()
            || !valid(group.trim_start_matches('='))
            || !valid(raw_path)
            || fields.next().is_some()
        {
            return Err(invalid(format!(
                "invalid ~/.config/p/roots.tsv line {}",
                i + 1
            )));
        }
        roots.push(Root {
            group: group.to_owned(),
            path,
            skip,
            marker,
        });
    }
    Ok(roots)
}

// Visit immediate children only. An =name rule is a shortcut to the root itself.
fn scan_root(root: &Root) -> io::Result<Vec<Entry>> {
    let mut items = Vec::new();
    if let Some(name) = root.group.strip_prefix('=') {
        return Ok(vec![Entry::new(name.into(), root.path.clone())]);
    }
    for child in fs::read_dir(&root.path)? {
        let child = child?;
        let Ok(base) = child.file_name().into_string() else {
            continue;
        };
        if base.starts_with('.') || root.skip.contains(&base) || !child.file_type()?.is_dir() {
            continue;
        }
        let path = child.path();
        if path.join(".git").is_file()
            || root
                .marker
                .as_ref()
                .is_some_and(|marker| !path.join(marker).is_file())
        {
            continue;
        }
        if fs::read_dir(&path)?
            .any(|f| f.is_ok_and(|x| !x.file_name().as_encoded_bytes().starts_with(b".")))
        {
            items.push(Entry::new(format!("{}/{}", root.group, slug(&path)?), path));
        }
    }
    Ok(items)
}

fn discover(home: &Path) -> io::Result<Vec<Entry>> {
    let mut items = Vec::new();
    for root in roots(home)? {
        if root.path.is_dir() {
            items.extend(scan_root(&root)?);
        }
    }
    items.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(items)
}

fn registration(home: &Path, args: &[String]) -> io::Result<Entry> {
    let [dir, rest @ ..] = args else {
        return Err(invalid("usage: p register DIR [NAME]"));
    };
    if rest.len() > 1 || dir.is_empty() {
        return Err(invalid("usage: p register DIR [NAME]"));
    }
    let path = expand(home, dir).canonicalize()?;
    if !path.is_dir() || path == home || path.parent().is_none() {
        return Err(invalid("expected a project directory"));
    }
    if path.ancestors().take_while(|p| *p != home).any(|p| {
        p.join(".git").is_file()
            || matches!(
                p.file_name().and_then(|s| s.to_str()),
                Some(".git" | ".worktrees" | "node_modules")
            )
    }) {
        return Err(invalid("skipping a linked checkout or internal directory"));
    }
    let name = match rest.first() {
        Some(name) => name.clone(),
        None => auto_name(&roots(home)?, &path)?,
    };
    Ok(Entry::new(name, path))
}

// The most specific scan root above a directory supplies its group.
fn auto_name(rules: &[Root], path: &Path) -> io::Result<String> {
    let base = slug(path)?;
    Ok(
        if let Some(fixed) = rules
            .iter()
            .find(|r| r.path == path && r.group.starts_with('='))
        {
            fixed.group[1..].into()
        } else if let Some(root) = rules
            .iter()
            .filter(|r| !r.group.starts_with('=') && path != r.path && path.starts_with(&r.path))
            .max_by_key(|r| r.path.components().count())
        {
            format!("{}/{base}", root.group)
        } else {
            base
        },
    )
}

fn addition(home: &Path, args: &[String]) -> io::Result<(Entry, bool)> {
    let (name, dir) = match args {
        [] => (None, "."),
        [arg] if arg.contains('/') || matches!(arg.as_str(), "." | ".." | "~") => {
            (None, arg.as_str())
        }
        [name] => (Some(name), "."),
        [name, dir] => (Some(name), dir.as_str()),
        _ => return Err(invalid("usage: p add [NAME] [DIR]")),
    };
    let path = expand(home, dir)
        .canonicalize()
        .map_err(|e| invalid(format!("{dir}: {e}")))?;
    if !path.is_dir() {
        return Err(invalid(format!("{dir} is not a directory")));
    }
    let auto_name = name.is_none();
    let name = match name {
        Some(name) => name.clone(),
        None => slug(&path)?,
    };
    Ok((Entry::new(name, path), auto_name))
}

fn save(index: &Path, text: &str) -> io::Result<()> {
    // Write beside the index, then atomically swap it in for concurrent readers.
    let temp = index.with_extension(format!("{}.tmp", std::process::id()));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temp)?;
    let result = file
        .write_all(text.as_bytes())
        .and_then(|_| fs::rename(&temp, index));
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

// Use a stable lock file across atomic replacements of the data file.
fn lock_for(path: &Path) -> io::Result<fs::File> {
    let lock = OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(path.with_extension("lock"))?;
    lock.lock()?;
    Ok(lock)
}

fn description_args(args: &[String]) -> io::Result<(Vec<String>, Option<&str>)> {
    let mut positional = Vec::new();
    let mut desc = None;
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let value = if arg == "--desc" {
            args.next()
                .ok_or_else(|| invalid("--desc needs a description"))?
                .as_str()
        } else if let Some(value) = arg.strip_prefix("--desc=") {
            value
        } else {
            positional.push(arg.clone());
            continue;
        };
        if !valid(value) || value.trim().is_empty() || desc.replace(value.trim()).is_some() {
            return Err(invalid("use one nonempty, single-line --desc"));
        }
    }
    Ok((positional, desc))
}

// Edit only this field. Keep comments, shortcut ordering and directory spelling.
fn set_description(index: &Path, text: &str, entry: &Entry, value: &str) -> io::Result<()> {
    if value.chars().any(char::is_control) {
        return Err(invalid("descriptions must be one line without tabs"));
    }
    let value = value.trim();
    if entry.description == value {
        return Ok(());
    }
    let prefix = format!("{}\t", entry.name);
    let mut result = String::new();
    for line in text.split_inclusive('\n') {
        if let Some(row) = line.strip_prefix(&prefix) {
            let path = row.split(['\t', '\r', '\n']).next().unwrap();
            result.push_str(&prefix);
            result.push_str(path);
            if !value.is_empty() {
                result.push('\t');
                result.push_str(value);
            }
            if line.ends_with("\r\n") {
                result.push('\r')
            }
            if line.ends_with('\n') {
                result.push('\n')
            }
        } else {
            result.push_str(line);
        }
    }
    save(index, &result)
}

fn describe(home: &Path, index: &Path, args: &[String]) -> io::Result<u8> {
    if !(1..=2).contains(&args.len()) {
        return Err(invalid("usage: p describe NAME [TEXT]"));
    }
    let _lock = (args.len() == 2).then(|| lock_for(index)).transpose()?;
    let text = read_index(index)?;
    let entries = parse(home, &text)?;
    let name = &args[0];
    let mut candidates = entries.iter().filter(|e| leaf(&e.name) == name);
    let entry = if let Some(entry) = entries.iter().find(|e| &e.name == name) {
        entry
    } else if let (Some(entry), None) = (candidates.next(), candidates.next()) {
        entry
    } else {
        return Err(invalid("use an exact, unambiguous name from p find"));
    };
    if let Some(value) = args.get(1) {
        set_description(index, &text, entry, value)?;
    } else {
        println!("{}", entry.description);
    }
    Ok(0)
}

fn valid_shortcut(name: &str) -> bool {
    valid(name) && name.trim() == name && !name.starts_with(['#', '-']) && !COMMANDS.contains(&name)
}

fn edit(home: &Path, index: &Path, cmd: &str, args: &[String]) -> io::Result<u8> {
    print!("{}", apply(home, index, cmd, args)?);
    Ok(0)
}

// Returns the lines to print, so p new can register without writing to stdout.
fn apply(home: &Path, index: &Path, cmd: &str, args: &[String]) -> io::Result<String> {
    let (positional, desc) = if matches!(cmd, "add" | "register") {
        description_args(args)?
    } else {
        (args.to_vec(), None)
    };
    let args = positional.as_slice();
    let preview = cmd == "scan" && args == ["--dry-run"];
    let (candidates, reuse_path) = match cmd {
        "register" => (vec![registration(home, args)?], true),
        "scan" if preview || args.is_empty() => (discover(home)?, false),
        "scan" => return Err(invalid("usage: p scan [--dry-run]")),
        "rm" if args.len() == 1 => (Vec::new(), false),
        "rm" => return Err(invalid("usage: p rm NAME")),
        _ => {
            let (entry, auto_name) = addition(home, args)?;
            (vec![entry], auto_name && desc.is_some())
        }
    };
    let _lock = (!preview).then(|| lock_for(index)).transpose()?;
    let mut text = read_index(index)?;
    let mut entries = parse(home, &text)?;
    if cmd == "rm" {
        let name = &args[0];
        let found = entries
            .iter()
            .find(|e| e.name == *name)
            .ok_or_else(|| invalid("use p rm NAME with the exact name shown by p find"))?;
        let prefix = format!("{}\t", found.name);
        let updated = text
            .split_inclusive('\n')
            .filter(|line| !line.starts_with(&prefix))
            .collect::<String>();
        save(index, &updated)?;
        return Ok(String::new());
    }
    let mut added = String::new();
    for mut entry in candidates {
        if let Some(value) = desc {
            entry.description = value.to_owned();
        }
        let name = &entry.name;
        if reuse_path || desc.is_some() {
            if let Some(old) = entries.iter().find(|e| {
                e.path == entry.path
                    && (reuse_path
                        || e.name.eq_ignore_ascii_case(name)
                        || leaf(&e.name).eq_ignore_ascii_case(name))
            }) {
                if let Some(value) = desc {
                    if cmd == "add" || old.description.is_empty() {
                        set_description(index, &text, old, value)?;
                    }
                }
                return Ok(format!("{}\t{}\n", old.name, old.path.display()));
            }
        }
        if !valid_shortcut(name) || !entry.path.to_str().is_some_and(valid) {
            return Err(invalid(format!(
                "invalid or reserved project name or path: {entry:?}"
            )));
        }
        if entries.iter().any(|e| {
            e.path == entry.path && (cmd == "scan" || leaf(&e.name).eq_ignore_ascii_case(name))
        }) {
            continue;
        }
        if let Some(old) = entries.iter().find(|e| {
            e.name.eq_ignore_ascii_case(name)
                || (cmd != "scan"
                    && leaf(&e.name).eq_ignore_ascii_case(name)
                    && e.path != entry.path)
        }) {
            if old.path == entry.path {
                continue;
            }
            if cmd == "scan" {
                eprintln!(
                    "p: keeping {name} at {}. Skipping {}",
                    old.path.display(),
                    entry.path.display()
                );
                continue;
            }
            return Err(invalid(format!(
                "{} already points to {}. Use a different name.",
                old.name,
                old.path.display()
            )));
        }
        added.push_str(&entry.row(home));
        added.push('\n');
        entries.push(entry);
    }
    if !added.is_empty() && !preview {
        if text.is_empty() {
            text.push_str(HEADER)
        }
        if !text.ends_with('\n') {
            text.push('\n')
        }
        text.push_str(&added);
        save(index, &text)?;
    }
    if cmd == "register" {
        let e = entries.last().unwrap();
        added = format!("{}\t{}\n", e.name, e.path.display());
    }
    Ok(added)
}

fn read_index(index: &Path) -> io::Result<String> {
    match fs::read_to_string(index) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(String::new()),
        other => other,
    }
}

fn run(args: &[String]) -> io::Result<u8> {
    let home = PathBuf::from(env::var_os("HOME").ok_or_else(|| invalid("HOME is unset"))?);
    let index = home.join(".projects");
    let (cmd, rest) = args
        .split_first()
        .map_or(("list", &[][..]), |(a, rest)| (a.as_str(), rest));
    match cmd {
        "help" | "-h" | "--help" => {
            println!("{HELP}");
            return Ok(0);
        }
        "-V" | "--version" => {
            println!("p {VERSION}");
            return Ok(0);
        }
        "init" => return setup::init(rest),
        "skill" => return setup::skill(&home, rest),
        "--visited" if rest.len() == 1 => {
            picker::visited(&home, &rest[0])?;
            return Ok(0);
        }
        "doctor" => return doctor::run(&home, &index, rest),
        "describe" => return describe(&home, &index, rest),
        "new" => return new::run(&home, &index, rest),
        "scan" | "add" | "register" | "rm" => return edit(&home, &index, cmd, rest),
        _ => (),
    }
    let entries = parse(&home, &read_index(&index)?)?;
    match cmd {
        "list" | "ls" | "find" => list(&entries, rest),
        "check" => {
            let mut missing = 0;
            let mut dirs = HashSet::new();
            for e in &entries {
                dirs.insert(&e.path);
                if !e.path.is_dir() {
                    println!("{}\t{}", e.name, e.path.display());
                    missing += 1;
                }
            }
            eprintln!(
                "{} names, {} directories, {missing} missing",
                entries.len(),
                dirs.len()
            );
            Ok(u8::from(missing != 0))
        }
        "path" | "--jump" => {
            let interactive =
                cmd == "--jump" && io::stdin().is_terminal() && io::stderr().is_terminal();
            lookup(&home, &entries, rest.join(" "), interactive)
        }
        _ if cmd.starts_with('-') => Err(invalid("unknown option. Try p --help")),
        _ => lookup(&home, &entries, args.join(" "), false),
    }
}

fn main() -> ExitCode {
    match run(&env::args().skip(1).collect::<Vec<_>>()) {
        Ok(code) => ExitCode::from(code),
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("p: {e}");
            ExitCode::from(if e.kind() == io::ErrorKind::InvalidInput {
                2
            } else {
                1
            })
        }
    }
}
