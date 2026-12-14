//! Shell setup and the coding-agent skill. Both are built into the binary so
//! an installed p never depends on a checkout.
use super::{invalid, short};
use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

const FISH: &str = concat!(include_str!("p.fish"), "\n", include_str!("completions.fish"));
const ZSH: &str = include_str!("p.zsh");
const SKILL: &[(&str, &str)] = &[
    ("SKILL.md", include_str!("skills/project-index/SKILL.md")),
    ("agents/openai.yaml", include_str!("skills/project-index/agents/openai.yaml")),
];

/// p init fish|zsh prints the shell function for the user's shell config.
pub fn init(args: &[String]) -> io::Result<u8> {
    let script = match args {
        [shell] if shell == "fish" => FISH,
        [shell] if shell == "zsh" => ZSH,
        _ => return Err(invalid("usage: p init fish|zsh")),
    };
    io::stdout().lock().write_all(script.as_bytes())?;
    Ok(0)
}

fn skills_dir(home: &Path, agent: &str) -> Option<PathBuf> {
    let (var, default) = match agent {
        "codex" => ("CODEX_HOME", ".codex"),
        "claude" => ("CLAUDE_CONFIG_DIR", ".claude"),
        _ => return None,
    };
    let base = env::var_os(var)
        .filter(|v| !v.is_empty())
        .map_or_else(|| home.join(default), PathBuf::from);
    Some(base.join("skills"))
}

fn is_ours(target: &Path) -> bool {
    fs::read_to_string(target.join("SKILL.md"))
        .is_ok_and(|text| text.lines().any(|l| l.trim() == "name: project-index"))
}

/// Install or update the skill in one agent's skills folder. Earlier versions
/// linked a checkout there, so a link to a project-index skill is replaced.
/// Anything else already at that path is left alone.
fn install(home: &Path, skills: &Path) -> io::Result<()> {
    let target = skills.join("project-index");
    let shown = short(home, &target);
    let refuse = || {
        io::Error::other(format!("{shown} holds something else. Move it aside and try again"))
    };
    let verb = match fs::symlink_metadata(&target) {
        Ok(m) if m.file_type().is_symlink() => {
            if !fs::read_link(&target)?.ends_with("skills/project-index") {
                return Err(refuse());
            }
            fs::remove_file(&target)?;
            "Updated"
        }
        Ok(m) if m.is_dir() && is_ours(&target) => {
            let current = SKILL
                .iter()
                .all(|(file, text)| fs::read_to_string(target.join(file)).is_ok_and(|t| t == *text));
            if current {
                println!("Already up to date: {shown}");
                return Ok(());
            }
            "Updated"
        }
        Ok(_) => return Err(refuse()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => "Installed",
        Err(e) => return Err(e),
    };
    for (file, text) in SKILL {
        let path = target.join(file);
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(path, text)?;
    }
    println!("{verb} the project-index skill in {shown}");
    Ok(())
}

/// p skill install [codex] [claude]. With no agent named, installs for each
/// agent whose config folder exists.
pub fn skill(home: &Path, args: &[String]) -> io::Result<u8> {
    const USAGE: &str = "usage: p skill install [codex] [claude]";
    let Some((cmd, named)) = args.split_first() else {
        return Err(invalid(USAGE));
    };
    if cmd != "install" {
        return Err(invalid(USAGE));
    }
    let mut targets = Vec::new();
    for agent in named {
        let dir = skills_dir(home, agent).ok_or_else(|| invalid(USAGE))?;
        if !targets.contains(&dir) {
            targets.push(dir);
        }
    }
    if named.is_empty() {
        targets = ["codex", "claude"]
            .iter()
            .filter_map(|a| skills_dir(home, a))
            .filter(|d| d.parent().is_some_and(Path::is_dir))
            .collect();
        if targets.is_empty() {
            eprintln!("p: found no Codex or Claude Code settings. Name one: p skill install codex|claude");
            return Ok(1);
        }
    }
    for dir in &targets {
        install(home, dir)?;
    }
    println!("Start a new agent session to load it.");
    Ok(0)
}
