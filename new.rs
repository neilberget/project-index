//! p new: pick a parent folder, create the project directory and index it.
//! The shell captures stdout for cd, so the prompt and notes go to stderr.
use super::{
    apply, auto_name, description_args, expand, invalid, leaf, parse, read_index, roots, short,
    slug, valid, Root,
};
use std::io::{self, IsTerminal};
use std::path::{Path, PathBuf};
use std::{env, fs};

const USAGE: &str = "usage: p new NAME [--in GROUP|DIR] [--desc TEXT]";

// Scan roots that exist, in roots.tsv order. An =name rule is one directory,
// not a place for new projects.
fn parents(rules: &[Root], group: Option<&str>) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    for root in rules {
        if root.group.starts_with('=')
            || group.is_some_and(|wanted| !root.group.eq_ignore_ascii_case(wanted))
        {
            continue;
        }
        if let Ok(dir) = root.path.canonicalize() {
            if dir.is_dir() && !dirs.contains(&dir) {
                dirs.push(dir);
            }
        }
    }
    dirs
}

// The best guess is the root around the current directory. The rest follow
// in file order, so the first rule is the default from anywhere else.
fn suggestions(rules: &[Root]) -> Vec<PathBuf> {
    let mut dirs = parents(rules, None);
    let here = env::current_dir()
        .and_then(|dir| dir.canonicalize())
        .unwrap_or_default();
    let nearest = dirs
        .iter()
        .enumerate()
        .filter(|(_, dir)| here.starts_with(dir))
        .max_by_key(|(_, dir)| dir.components().count())
        .map(|(i, _)| i);
    if let Some(i) = nearest {
        dirs[..=i].rotate_right(1);
    }
    dirs
}

// --in and the prompt take a group from roots.tsv or any existing folder.
fn places(home: &Path, rules: &[Root], wanted: &str) -> io::Result<Vec<PathBuf>> {
    if !wanted.contains('/') && !wanted.starts_with(['~', '.']) {
        let dirs = parents(rules, Some(wanted));
        if !dirs.is_empty() {
            return Ok(dirs);
        }
    }
    match expand(home, wanted).canonicalize() {
        Ok(dir) if dir.is_dir() => Ok(vec![dir]),
        _ => Err(invalid(format!(
            "no project group or folder named {wanted:?}"
        ))),
    }
}

// Ask until one folder is left. Nothing is created before this returns.
fn choose(
    home: &Path,
    rules: &[Root],
    name: &str,
    mut dirs: Vec<PathBuf>,
) -> io::Result<Option<PathBuf>> {
    while dirs.len() > 1 {
        let mut rows = Vec::new();
        for dir in &dirs {
            let target = dir.join(name);
            rows.push((auto_name(rules, &target)?, short(home, &target)));
        }
        let width = rows.iter().map(|(n, _)| n.chars().count()).max().unwrap();
        eprintln!("Where should {name} go?");
        for (i, (shortcut, path)) in rows.iter().enumerate() {
            eprintln!("{:3}  {shortcut:<width$}  {path}", i + 1);
        }
        eprint!("Enter for 1, a number, or another group or folder (q cancels): ");
        let mut answer = String::new();
        if io::stdin().read_line(&mut answer)? == 0 {
            eprintln!();
            return Ok(None);
        }
        let answer = answer.trim();
        let picked = answer
            .parse::<usize>()
            .ok()
            .and_then(|n| n.checked_sub(1))
            .filter(|&i| i < dirs.len());
        if answer == "q" {
            return Ok(None);
        } else if let Some(i) = picked.or(answer.is_empty().then_some(0)) {
            dirs = vec![dirs.swap_remove(i)];
        } else {
            match places(home, rules, answer) {
                Ok(found) => dirs = found,
                Err(e) => eprintln!("p: {e}"),
            }
        }
    }
    Ok(dirs.pop())
}

pub fn run(home: &Path, index: &Path, args: &[String]) -> io::Result<u8> {
    let (positional, desc) = description_args(args)?;
    let mut words = Vec::new();
    let mut wanted = None;
    let mut rest = positional.iter();
    while let Some(arg) = rest.next() {
        let value = if arg == "--in" {
            rest.next().ok_or_else(|| invalid(USAGE))?.as_str()
        } else if let Some(value) = arg.strip_prefix("--in=") {
            value
        } else if arg.starts_with('-') {
            return Err(invalid(USAGE));
        } else {
            words.push(arg.as_str());
            continue;
        };
        if value.is_empty() || wanted.replace(value).is_some() {
            return Err(invalid(USAGE));
        }
    }
    if words.is_empty() {
        return Err(invalid(USAGE));
    }
    // Several words make one hyphenated folder. A prefix names the group.
    let full = words.join("-");
    let (group, name) = match full.split_once('/') {
        Some((group, name)) => (Some(group), name),
        None => (None, full.as_str()),
    };
    if !valid(name)
        || name.trim() != name
        || name.contains('/')
        || name.starts_with(['.', '-', '~'])
    {
        return Err(invalid(
            "expected a folder name such as river-atlas or work/river-atlas",
        ));
    }

    let rules = roots(home)?;
    let dirs = match (group, wanted) {
        (Some(_), Some(_)) => {
            return Err(invalid("give the group once, as GROUP/NAME or with --in"));
        }
        (Some(group), None) => {
            let dirs = parents(&rules, Some(group));
            if dirs.is_empty() {
                return Err(invalid(format!(
                    "no project group named {group:?}. Use --in DIR for another folder"
                )));
            }
            dirs
        }
        (None, Some(wanted)) => places(home, &rules, wanted)?,
        (None, None) => suggestions(&rules),
    };
    if dirs.is_empty() {
        return Err(invalid("no project folders found. Use --in DIR"));
    }

    // A project of the same name elsewhere is allowed, but worth knowing about.
    let base = slug(Path::new(name))?;
    for entry in parse(home, &read_index(index)?)?
        .iter()
        .filter(|e| leaf(&e.name).eq_ignore_ascii_case(&base))
    {
        eprintln!(
            "p: {} is already at {}",
            entry.name,
            short(home, &entry.path)
        );
    }

    let dir = if io::stdin().is_terminal() && io::stderr().is_terminal() {
        match choose(home, &rules, name, dirs)? {
            Some(dir) => dir,
            None => return Ok(1),
        }
    } else {
        dirs.into_iter().next().unwrap()
    };
    let target = dir.join(name);
    let mut register = vec![target
        .to_str()
        .ok_or_else(|| invalid("expected a UTF-8 path"))?
        .to_owned()];
    if let Some(desc) = desc {
        register.extend(["--desc".to_owned(), desc.to_owned()]);
    }
    fs::create_dir(&target).map_err(|e| {
        let place = short(home, &target);
        let message = match e.kind() {
            io::ErrorKind::AlreadyExists => format!("{place} already exists"),
            _ => format!("{place}: {e}"),
        };
        io::Error::new(e.kind(), message)
    })?;
    // Leave no empty folder behind when the shortcut can't be saved.
    let row = apply(home, index, "register", &register).inspect_err(|_| {
        let _ = fs::remove_dir(&target);
    })?;
    let (shortcut, path) = row.trim_end().split_once('\t').unwrap_or_default();
    eprintln!("p: created {shortcut} in {}", short(home, Path::new(path)));
    println!("{path}");
    Ok(0)
}
