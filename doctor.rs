//! Read-only diagnostics. Keep directory scans and history checks off the jump path.
use super::{
    index_rows, invalid, leaf, picker, quoted, read_index, roots, scan_root, short, slug, valid,
    valid_shortcut, Entry, ROOTS_FILE,
};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

struct Finding {
    level: &'static str,
    kind: &'static str,
    name: String,
    path: PathBuf,
    message: String,
}

#[derive(Default)]
struct Report {
    names: usize,
    directories: usize,
    described: usize,
    roots: usize,
    findings: Vec<Finding>,
}

fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

impl Report {
    fn add(
        &mut self,
        level: &'static str,
        kind: &'static str,
        name: &str,
        path: &Path,
        message: &str,
    ) {
        self.findings.push(Finding {
            level,
            kind,
            name: name.into(),
            path: path.into(),
            message: message.into(),
        });
    }

    fn render(&self, home: &Path, json: bool, verbose: bool) -> io::Result<u8> {
        let errors = self.findings.iter().filter(|f| f.level == "error").count();
        let aliases = self.names - self.directories;
        let mut out = io::BufWriter::new(io::stdout().lock());
        if json {
            write!(
                out,
                r#"{{"ok":{},"names":{},"directories":{},"aliases":{},"described":{},"roots":{},"findings":["#,
                errors == 0,
                self.names,
                self.directories,
                aliases,
                self.described,
                self.roots
            )?;
            for (i, f) in self.findings.iter().enumerate() {
                if i != 0 {
                    write!(out, ",")?;
                }
                write!(
                    out,
                    r#"{{"level":"{}","kind":"{}","name":{},"path":{},"message":{}}}"#,
                    f.level,
                    f.kind,
                    quoted(&f.name),
                    quoted(&f.path.to_string_lossy()),
                    quoted(&f.message)
                )?;
            }
            writeln!(out, "]}}")?;
        } else {
            writeln!(
                out,
                "{}   {}   {}",
                count(self.names, "name", "names"),
                count(self.directories, "directory", "directories"),
                count(aliases, "alias", "aliases")
            )?;
            writeln!(
                out,
                "{}   {}/{} described",
                count(self.roots, "scan root", "scan roots"),
                self.described,
                self.directories
            )?;
            for level in ["error", "info", "detail"] {
                if level == "detail" && !verbose {
                    continue;
                }
                for f in self.findings.iter().filter(|f| f.level == level) {
                    let mark = if level == "error" { "!" } else { "·" };
                    if f.kind == "ambiguous" {
                        writeln!(out, "{mark} {}  →  {}", f.name, f.message)?;
                        continue;
                    }
                    write!(out, "{mark} {}", f.message)?;
                    if !f.name.is_empty() {
                        write!(out, "  {}", f.name)?;
                    }
                    if !f.path.as_os_str().is_empty() {
                        write!(out, "  {}", short(home, &f.path))?;
                    }
                    writeln!(out)?;
                }
            }
            if self.findings.iter().any(|f| f.kind == "missing") {
                writeln!(
                    out,
                    "Verify moves before using p rm NAME to forget a shortcut."
                )?;
            }
            if errors == 0 {
                writeln!(out, "OK   No errors found.")?;
            } else {
                writeln!(
                    out,
                    "Found {}. No changes made.",
                    count(errors, "error", "errors")
                )?;
            }
        }
        out.flush()?;
        Ok(u8::from(errors > 0))
    }
}

fn scan(home: &Path, report: &mut Report) -> Vec<Entry> {
    let config = home.join(ROOTS_FILE);
    let custom = config.exists();
    let roots = match roots(home) {
        Ok(roots) => roots,
        Err(e) => {
            report.add("error", "invalid_roots", "", &config, &e.to_string());
            return vec![];
        }
    };
    let mut candidates = Vec::new();
    for root in roots {
        match fs::metadata(&root.path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound && !custom => continue,
            Err(e) => report.add(
                "error",
                "unavailable_root",
                &root.group,
                &root.path,
                &format!("Check scan root ({e})"),
            ),
            Ok(m) if !m.is_dir() => report.add(
                "error",
                "unavailable_root",
                &root.group,
                &root.path,
                "Scan root is not a directory",
            ),
            Ok(_) => match scan_root(&root) {
                Ok(items) => {
                    report.roots += 1;
                    candidates.extend(items);
                }
                Err(e) => report.add(
                    "error",
                    "scan_error",
                    &root.group,
                    &root.path,
                    &format!("Cannot scan ({e})"),
                ),
            },
        }
    }
    candidates.sort_by(|a, b| a.name.cmp(&b.name).then(a.path.cmp(&b.path)));
    candidates
}

fn audit(entries: &[Entry], candidates: Vec<Entry>, report: &mut Report) {
    let mut folders = BTreeMap::<&Path, Vec<&Entry>>::new();
    let mut by_leaf = BTreeMap::<String, BTreeMap<&Path, &str>>::new();
    let mut names = HashMap::new();
    for e in entries {
        folders.entry(&e.path).or_default().push(e);
        names.insert(e.name.to_lowercase(), e.path.clone());
        by_leaf
            .entry(leaf(&e.name).to_ascii_lowercase())
            .or_default()
            .entry(&e.path)
            .or_insert(&e.name);
        if !valid_shortcut(&e.name) {
            report.add(
                "error",
                "reserved_name",
                &e.name,
                &e.path,
                "Rename reserved or invalid shortcut in ~/.projects",
            );
        }
    }
    report.names = entries.len();
    report.directories = folders.len();
    let mut missing = HashSet::new();
    for (path, group) in &folders {
        let name = &group[0].name;
        if group.len() > 1 {
            let aliases = group
                .iter()
                .map(|e| e.name.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            report.add("detail", "aliases", &aliases, path, "Shared directory");
        }
        if group.iter().any(|e| !e.description.is_empty()) {
            report.described += 1;
        } else {
            report.add("detail", "no_description", name, path, "No description");
        }
        match fs::metadata(path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                report.add("error", "missing", name, path, "Missing directory");
                if let Ok(base) = slug(path) {
                    missing.insert(base);
                }
            }
            Err(e) => report.add(
                "error",
                "inaccessible",
                name,
                path,
                &format!("Cannot access directory ({e})"),
            ),
            Ok(m) if !m.is_dir() => {
                report.add("error", "not_directory", name, path, "Expected a directory")
            }
            Ok(_) if path.join(".git").is_file() => report.add(
                "info",
                "git_file",
                name,
                path,
                "Linked checkout or submodule",
            ),
            Ok(_) => (),
        }
    }
    for (base, group) in by_leaf {
        if group.len() > 1 && !names.contains_key(&base) {
            report.add(
                "info",
                "ambiguous",
                &base,
                Path::new(""),
                &group.values().copied().collect::<Vec<_>>().join(" or "),
            );
        }
    }

    let mut seen = HashSet::new();
    for e in candidates {
        if folders.contains_key(e.path.as_path()) || !seen.insert(e.path.clone()) {
            continue;
        }
        if !valid_shortcut(&e.name) || !e.path.to_str().is_some_and(valid) {
            report.add(
                "error",
                "invalid_candidate",
                "",
                Path::new(""),
                &format!("Invalid scan candidate {:?}", e.path),
            );
            continue;
        }
        if slug(&e.path).is_ok_and(|base| missing.contains(&base)) {
            report.add("info", "possible_move", &e.name, &e.path, "Possible move");
        } else if let Some(old) = names.get(&e.name.to_lowercase()) {
            report.add(
                "error",
                "conflict",
                &e.name,
                &e.path,
                &format!("Scan name already used by {}", old.display()),
            );
        } else {
            report.add(
                "info",
                "unindexed",
                &e.name,
                &e.path,
                "Available via p scan",
            );
            names.insert(e.name.to_lowercase(), e.path);
        }
    }
}

fn history(home: &Path, entries: &[Entry], report: &mut Report) {
    let paths: HashSet<_> = entries.iter().map(|e| e.path.as_path()).collect();
    for file in [picker::RECENT, picker::PICKS] {
        let path = home.join(file);
        let text = match read_index(&path) {
            Ok(text) => text,
            Err(e) => {
                report.add("error", "unreadable_history", "", &path, &e.to_string());
                continue;
            }
        };
        for (i, line) in text.lines().enumerate() {
            let (query, dir) = if file == picker::RECENT {
                ("", line)
            } else {
                line.split_once('\t').unwrap_or_default()
            };
            let dir = Path::new(dir);
            if !dir.is_absolute()
                || (file == picker::PICKS && !valid(query))
                || !dir.to_str().is_some_and(valid)
            {
                report.add(
                    "info",
                    "invalid_history",
                    "",
                    &path,
                    &format!("Ignored history row {}", i + 1),
                );
            } else if !paths.contains(dir) || !dir.is_dir() {
                report.add("info", "stale_history", query, dir, "Ignored stale history");
            }
        }
    }
}

pub fn run(home: &Path, index: &Path, args: &[String]) -> io::Result<u8> {
    let json = args == ["--json"];
    let verbose = args == ["--verbose"] || args == ["-v"];
    if !args.is_empty() && !json && !verbose {
        return Err(invalid("usage: p doctor [--verbose|--json]"));
    }
    let mut report = Report::default();
    let mut entries = Vec::new();
    match read_index(index) {
        Ok(text) => {
            for row in index_rows(home, &text) {
                match row {
                    Ok(entry) => entries.push(entry),
                    Err(e) => {
                        report.add("error", "invalid_index", "", Path::new(""), &e.to_string())
                    }
                }
            }
        }
        Err(e) => report.add("error", "unreadable_index", "", index, &e.to_string()),
    }
    if entries.is_empty() && report.findings.is_empty() {
        report.add(
            "info",
            "empty",
            "",
            index,
            "Empty index. Try p scan or p add",
        );
    }
    // An incomplete index would make valid history look stale and folders look new.
    let readable = !report.findings.iter().any(|f| f.level == "error");
    let candidates = scan(home, &mut report);
    audit(
        &entries,
        if readable { candidates } else { Vec::new() },
        &mut report,
    );
    if readable {
        history(home, &entries, &mut report);
    }
    report.render(home, json, verbose)
}
