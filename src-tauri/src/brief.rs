//! The Project Brief: a compact (~1.5k token) map of the repo that every new
//! agent gets at session start, so it does not burn tokens re-exploring.
//! Built deterministically from the file tree and manifests (free), cached in
//! `.weft/brief.md`, and only rebuilt when the repo's structure changes.

use crate::util::{est_tokens, run_claude_print, truncate, weft_dir};
use ignore::WalkBuilder;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::Path;

const MAX_BRIEF_CHARS: usize = 7000;

const SKIP_DIRS: &[&str] = &[
    ".git", ".weft", "node_modules", "target", "dist", "build", ".next", ".nuxt", "out",
    "__pycache__", ".venv", "venv", "vendor", ".idea", ".vscode", "coverage", ".turbo",
    ".cache", ".gradle", "Pods", ".dart_tool",
];

const MANIFESTS: &[&str] = &[
    "package.json", "Cargo.toml", "pyproject.toml", "go.mod", "requirements.txt", "Gemfile",
    "composer.json", "pom.xml", "build.gradle", "build.gradle.kts", "CMakeLists.txt",
    "Makefile", "deno.json", "pubspec.yaml", "setup.py",
];

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase")]
pub struct BriefMeta {
    pub fingerprint: u64,
    pub edited: bool,
    pub enhanced: bool,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct BriefInfo {
    pub text: String,
    pub tokens: usize,
    pub stale: bool,
    pub edited: bool,
    pub enhanced: bool,
    pub files: usize,
}

struct Scan {
    files: Vec<(String, u64)>,
    fingerprint: u64,
}

fn scan(root: &Path) -> Scan {
    let mut files = Vec::new();
    let walker = WalkBuilder::new(root)
        .hidden(true)
        .git_ignore(true)
        .git_exclude(true)
        .require_git(false)
        .follow_links(false)
        .filter_entry(|e| {
            let is_dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
            !(is_dir && SKIP_DIRS.contains(&e.file_name().to_string_lossy().as_ref()))
        })
        .build();
    for ent in walker.flatten() {
        if files.len() >= 40_000 {
            break;
        }
        if !ent.file_type().map(|t| t.is_file()).unwrap_or(false) {
            continue;
        }
        let rel = ent
            .path()
            .strip_prefix(root)
            .unwrap_or(ent.path())
            .to_string_lossy()
            .replace('\\', "/");
        let size = ent.metadata().map(|m| m.len()).unwrap_or(0);
        files.push((rel, size));
    }
    files.sort();
    // Structural fingerprint: the set of paths + manifest contents. Editing a
    // file's body does not invalidate the brief; adding/removing files does.
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for (p, _) in &files {
        p.hash(&mut h);
    }
    for m in MANIFESTS {
        if let Ok(s) = fs::read_to_string(root.join(m)) {
            s.hash(&mut h);
        }
    }
    Scan { fingerprint: h.finish(), files }
}

fn language(ext: &str) -> Option<&'static str> {
    Some(match ext {
        "ts" | "tsx" | "mts" | "cts" => "TypeScript",
        "js" | "jsx" | "mjs" | "cjs" => "JavaScript",
        "rs" => "Rust",
        "py" => "Python",
        "go" => "Go",
        "java" => "Java",
        "kt" | "kts" => "Kotlin",
        "swift" => "Swift",
        "c" | "h" => "C",
        "cpp" | "cc" | "cxx" | "hpp" | "hh" => "C++",
        "cs" => "C#",
        "rb" => "Ruby",
        "php" => "PHP",
        "html" | "htm" => "HTML",
        "css" | "scss" | "sass" | "less" => "CSS",
        "vue" => "Vue",
        "svelte" => "Svelte",
        "dart" => "Dart",
        "lua" => "Lua",
        "sql" => "SQL",
        "sh" | "bash" | "ps1" | "psm1" => "Shell",
        "zig" => "Zig",
        "ex" | "exs" => "Elixir",
        "scala" => "Scala",
        "gd" => "GDScript",
        _ => return None,
    })
}

fn ext_of(p: &str) -> String {
    p.rsplit('/').next().and_then(|f| f.rsplit_once('.')).map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default()
}

fn push(out: &mut String, s: impl AsRef<str>) {
    out.push_str(s.as_ref());
    out.push('\n');
}

fn toml_section_keys(text: &str, section: &str, cap: usize) -> Vec<String> {
    let mut in_sec = false;
    let mut keys = Vec::new();
    for line in text.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            in_sec = t == format!("[{section}]");
            continue;
        }
        if in_sec && !t.is_empty() && !t.starts_with('#') {
            if let Some((k, _)) = t.split_once('=') {
                keys.push(k.trim().trim_matches('"').to_string());
                if keys.len() >= cap {
                    break;
                }
            }
        }
    }
    keys
}

fn toml_value(text: &str, section: &str, key: &str) -> Option<String> {
    let mut in_sec = false;
    for line in text.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            in_sec = t == format!("[{section}]");
            continue;
        }
        if in_sec {
            if let Some((k, v)) = t.split_once('=') {
                if k.trim() == key {
                    return Some(v.trim().trim_matches('"').to_string());
                }
            }
        }
    }
    None
}

fn build_text(root: &Path, s: &Scan) -> String {
    let name = root.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "project".into());
    let mut out = String::new();
    push(&mut out, format!("# {name} — project brief"));
    push(&mut out, format!("_Auto-generated by Weft from the repo structure ({} files indexed). Paths are relative to the repo root._", s.files.len()));
    push(&mut out, "");

    // ---- Stack
    let mut langs: HashMap<&str, usize> = HashMap::new();
    for (p, _) in &s.files {
        if let Some(l) = language(&ext_of(p)) {
            *langs.entry(l).or_default() += 1;
        }
    }
    let mut langs: Vec<_> = langs.into_iter().collect();
    langs.sort_by(|a, b| b.1.cmp(&a.1));
    push(&mut out, "## Stack");
    if !langs.is_empty() {
        let l: Vec<String> = langs.iter().take(6).map(|(l, n)| format!("{l} ({n})")).collect();
        push(&mut out, format!("- Languages: {}", l.join(", ")));
    }
    let mut commands: Vec<String> = Vec::new();
    if let Ok(pj) = fs::read_to_string(root.join("package.json")) {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&pj) {
            let pname = v["name"].as_str().unwrap_or("");
            let desc = v["description"].as_str().unwrap_or("");
            push(&mut out, format!("- package.json: `{pname}`{}", if desc.is_empty() { String::new() } else { format!(" — {}", truncate(desc, 140)) }));
            let mut deps: Vec<String> = Vec::new();
            for k in ["dependencies", "devDependencies"] {
                if let Some(o) = v[k].as_object() {
                    deps.extend(o.keys().cloned());
                }
            }
            if !deps.is_empty() {
                let more = deps.len().saturating_sub(28);
                deps.truncate(28);
                push(&mut out, format!("- JS deps: {}{}", deps.join(", "), if more > 0 { format!(" (+{more} more)") } else { String::new() }));
            }
            if let Some(ws) = v.get("workspaces") {
                push(&mut out, format!("- Workspaces: {}", truncate(&ws.to_string(), 160)));
            }
            let pm = if root.join("pnpm-lock.yaml").exists() {
                "pnpm"
            } else if root.join("yarn.lock").exists() {
                "yarn"
            } else if root.join("bun.lockb").exists() || root.join("bun.lock").exists() {
                "bun"
            } else {
                "npm"
            };
            if let Some(scripts) = v["scripts"].as_object() {
                for (k, val) in scripts.iter().take(20) {
                    commands.push(format!("`{pm} run {k}` → {}", truncate(val.as_str().unwrap_or(""), 90)));
                }
            }
        }
    }
    for (rel, label) in s.files.iter().filter(|(p, _)| p.ends_with("Cargo.toml")).take(6).map(|(p, _)| (p.clone(), "Cargo.toml")) {
        if let Ok(t) = fs::read_to_string(root.join(&rel)) {
            let pname = toml_value(&t, "package", "name").unwrap_or_default();
            let deps = toml_section_keys(&t, "dependencies", 20);
            let ws = t.contains("[workspace]");
            push(&mut out, format!(
                "- {label} `{rel}`{}{}{}",
                if pname.is_empty() { String::new() } else { format!(": crate `{pname}`") },
                if ws { " (workspace)" } else { "" },
                if deps.is_empty() { String::new() } else { format!("; deps: {}", deps.join(", ")) }
            ));
        }
    }
    if root.join("Cargo.toml").exists() {
        commands.push("`cargo build`, `cargo test`, `cargo clippy`".into());
    }
    if let Ok(t) = fs::read_to_string(root.join("pyproject.toml")) {
        let pname = toml_value(&t, "project", "name").or_else(|| toml_value(&t, "tool.poetry", "name")).unwrap_or_default();
        push(&mut out, format!("- pyproject.toml: `{pname}`"));
    }
    if let Ok(t) = fs::read_to_string(root.join("go.mod")) {
        if let Some(m) = t.lines().find(|l| l.starts_with("module ")) {
            push(&mut out, format!("- go.mod: {}", m.trim()));
        }
        commands.push("`go build ./...`, `go test ./...`".into());
    }
    let others: Vec<&str> = MANIFESTS
        .iter()
        .copied()
        .filter(|m| !["package.json", "Cargo.toml", "pyproject.toml", "go.mod", "Makefile"].contains(m) && root.join(m).exists())
        .collect();
    if !others.is_empty() {
        push(&mut out, format!("- Also: {}", others.join(", ")));
    }
    if let Ok(t) = fs::read_to_string(root.join("Makefile")) {
        let targets: Vec<&str> = t
            .lines()
            .filter_map(|l| l.split_once(':').map(|(a, _)| a))
            .filter(|a| !a.is_empty() && !a.starts_with('.') && !a.starts_with('\t') && a.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'))
            .take(12)
            .collect();
        if !targets.is_empty() {
            commands.push(format!("make targets: {}", targets.join(", ")));
        }
    }
    push(&mut out, "");

    if !commands.is_empty() {
        push(&mut out, "## Commands");
        for c in commands {
            push(&mut out, format!("- {c}"));
        }
        push(&mut out, "");
    }

    // ---- Layout (depth-2 tree with file counts)
    push(&mut out, "## Layout");
    let mut top: BTreeMap<String, usize> = BTreeMap::new();
    let mut sub: BTreeMap<String, BTreeMap<String, usize>> = BTreeMap::new();
    let mut root_files: Vec<&str> = Vec::new();
    for (p, _) in &s.files {
        let parts: Vec<&str> = p.split('/').collect();
        if parts.len() == 1 {
            root_files.push(parts[0]);
            continue;
        }
        *top.entry(parts[0].to_string()).or_default() += 1;
        if parts.len() > 2 {
            *sub.entry(parts[0].to_string()).or_default().entry(parts[1].to_string()).or_default() += 1;
        }
    }
    let mut tops: Vec<_> = top.into_iter().collect();
    tops.sort_by(|a, b| b.1.cmp(&a.1));
    push(&mut out, "```");
    for (d, n) in tops.iter().take(24) {
        push(&mut out, format!("{d}/  ({n} files)"));
        if let Some(children) = sub.get(d) {
            let mut c: Vec<_> = children.iter().collect();
            c.sort_by(|a, b| b.1.cmp(a.1));
            for (cd, cn) in c.iter().take(10) {
                push(&mut out, format!("  {cd}/  ({cn})"));
            }
            if c.len() > 10 {
                push(&mut out, format!("  … {} more dirs", c.len() - 10));
            }
        }
    }
    if tops.len() > 24 {
        push(&mut out, format!("… {} more top-level dirs", tops.len() - 24));
    }
    if !root_files.is_empty() {
        let more = root_files.len().saturating_sub(24);
        root_files.truncate(24);
        push(&mut out, format!("(root) {}{}", root_files.join(", "), if more > 0 { format!(", … +{more}") } else { String::new() }));
    }
    push(&mut out, "```");
    push(&mut out, "");

    // ---- Entry points
    const ENTRY: &[&str] = &["main", "index", "app", "server", "lib", "cli", "program", "__main__", "manage", "App"];
    let entries: Vec<&str> = s
        .files
        .iter()
        .map(|(p, _)| p.as_str())
        .filter(|p| p.matches('/').count() <= 3 && language(&ext_of(p)).is_some())
        .filter(|p| {
            let f = p.rsplit('/').next().unwrap_or(p);
            let stem = f.rsplit_once('.').map(|(a, _)| a).unwrap_or(f);
            ENTRY.contains(&stem)
        })
        .take(16)
        .collect();
    if !entries.is_empty() {
        push(&mut out, "## Likely entry points");
        push(&mut out, entries.iter().map(|e| format!("`{e}`")).collect::<Vec<_>>().join(", "));
        push(&mut out, "");
    }

    // ---- Conventions
    let mut conv: Vec<String> = Vec::new();
    let tests = s.files.iter().filter(|(p, _)| {
        let l = p.to_ascii_lowercase();
        l.contains("/tests/") || l.starts_with("tests/") || l.contains("__tests__") || l.contains(".test.") || l.contains(".spec.") || l.contains("_test.") || l.rsplit('/').next().map(|f| f.starts_with("test_")).unwrap_or(false)
    }).count();
    if tests > 0 {
        conv.push(format!("{tests} test files"));
    }
    let cfgs = [
        ".eslintrc", ".eslintrc.json", ".eslintrc.js", "eslint.config.js", "eslint.config.mjs", "biome.json", ".prettierrc",
        "prettier.config.js", "rustfmt.toml", "clippy.toml", "ruff.toml", ".editorconfig", "tsconfig.json", ".golangci.yml",
        "vitest.config.ts", "jest.config.js", "jest.config.ts", "playwright.config.ts", "Dockerfile", "docker-compose.yml",
    ];
    let found: Vec<&str> = cfgs.iter().copied().filter(|c| root.join(c).exists()).collect();
    if !found.is_empty() {
        conv.push(format!("tooling: {}", found.join(", ")));
    }
    if let Ok(rd) = fs::read_dir(root.join(".github").join("workflows")) {
        let wf: Vec<String> = rd.flatten().map(|e| e.file_name().to_string_lossy().to_string()).take(8).collect();
        if !wf.is_empty() {
            conv.push(format!("CI: .github/workflows/{{{}}}", wf.join(", ")));
        }
    }
    for doc in ["CLAUDE.md", "AGENTS.md", "CONTRIBUTING.md"] {
        if root.join(doc).exists() {
            conv.push(format!("{doc} present{}", if doc == "CLAUDE.md" { " (Claude loads it automatically)" } else { "" }));
        }
    }
    if !conv.is_empty() {
        push(&mut out, "## Conventions & tooling");
        for c in conv {
            push(&mut out, format!("- {c}"));
        }
        push(&mut out, "");
    }

    // ---- README excerpt
    for rn in ["README.md", "readme.md", "Readme.md", "README.rst", "README.txt", "README"] {
        if let Ok(t) = fs::read_to_string(root.join(rn)) {
            let mut excerpt = String::new();
            let mut blank = false;
            for line in t.lines().take(60) {
                let l = line.trim_end();
                if l.contains("![") || l.contains("<img") || l.contains("[![") || l.starts_with("<p") || l.starts_with("</") {
                    continue;
                }
                if l.trim().is_empty() {
                    if blank {
                        continue;
                    }
                    blank = true;
                } else {
                    blank = false;
                }
                excerpt.push_str(l);
                excerpt.push('\n');
                if excerpt.len() > 1400 {
                    break;
                }
            }
            if !excerpt.trim().is_empty() {
                push(&mut out, format!("## README ({rn}, excerpt)"));
                push(&mut out, truncate(excerpt.trim(), 1400));
                push(&mut out, "");
            }
            break;
        }
    }

    truncate(out.trim_end(), MAX_BRIEF_CHARS)
}

fn meta_path(root: &Path) -> std::path::PathBuf {
    weft_dir(root).join("brief.meta.json")
}
fn brief_path(root: &Path) -> std::path::PathBuf {
    weft_dir(root).join("brief.md")
}

fn read_meta(root: &Path) -> BriefMeta {
    fs::read_to_string(meta_path(root)).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

fn write(root: &Path, text: &str, meta: &BriefMeta) -> Result<(), String> {
    fs::create_dir_all(weft_dir(root)).map_err(|e| e.to_string())?;
    fs::write(brief_path(root), text).map_err(|e| e.to_string())?;
    fs::write(meta_path(root), serde_json::to_string_pretty(meta).unwrap_or_default()).map_err(|e| e.to_string())
}

fn info(text: String, meta: &BriefMeta, stale: bool, files: usize) -> BriefInfo {
    BriefInfo { tokens: est_tokens(&text), text, stale, edited: meta.edited, enhanced: meta.enhanced, files }
}

/// Extract a `## Heading` section (heading included) from markdown.
pub fn section(text: &str, name: &str) -> Option<String> {
    let needle = name.to_ascii_lowercase();
    let mut out = String::new();
    let mut inside = false;
    for line in text.lines() {
        if line.starts_with("## ") {
            if inside {
                break;
            }
            inside = line[3..].to_ascii_lowercase().contains(&needle);
        }
        if inside {
            out.push_str(line);
            out.push('\n');
        }
    }
    if out.is_empty() { None } else { Some(out.trim_end().to_string()) }
}

fn with_summary(text: &str, summary: &str) -> String {
    let summary = summary.trim();
    let body = if summary.starts_with("## Summary") { summary.to_string() } else { format!("## Summary\n{summary}") };
    match text.find("\n## ") {
        Some(i) => format!("{}\n{}\n{}", &text[..i].trim_end(), body, &text[i..]),
        None => format!("{}\n\n{}", text.trim_end(), body),
    }
}

/// Load the cached brief, rebuilding it if the repo structure changed (unless the
/// user hand-edited it, in which case it is only flagged as stale).
pub fn load(root: &Path) -> Result<BriefInfo, String> {
    let s = scan(root);
    let meta = read_meta(root);
    let existing = fs::read_to_string(brief_path(root)).ok();
    match existing {
        Some(text) if meta.fingerprint == s.fingerprint => Ok(info(text, &meta, false, s.files.len())),
        Some(text) if meta.edited => Ok(info(text, &meta, true, s.files.len())),
        Some(text) => {
            let mut fresh = build_text(root, &s);
            if let Some(sum) = section(&text, "Summary") {
                fresh = with_summary(&fresh, &sum);
            }
            let m = BriefMeta { fingerprint: s.fingerprint, edited: false, enhanced: meta.enhanced };
            write(root, &fresh, &m)?;
            Ok(info(fresh, &m, false, s.files.len()))
        }
        None => {
            let text = build_text(root, &s);
            let m = BriefMeta { fingerprint: s.fingerprint, edited: false, enhanced: false };
            write(root, &text, &m)?;
            Ok(info(text, &m, false, s.files.len()))
        }
    }
}

/// The brief text as it is on disk (no rescan) — used for hook injection.
pub fn read_text(root: &Path) -> String {
    fs::read_to_string(brief_path(root)).unwrap_or_default()
}

pub fn rebuild(root: &Path) -> Result<BriefInfo, String> {
    let s = scan(root);
    let old = fs::read_to_string(brief_path(root)).unwrap_or_default();
    let meta = read_meta(root);
    let mut text = build_text(root, &s);
    if let Some(sum) = section(&old, "Summary") {
        text = with_summary(&text, &sum);
    }
    let m = BriefMeta { fingerprint: s.fingerprint, edited: false, enhanced: meta.enhanced };
    write(root, &text, &m)?;
    Ok(info(text, &m, false, s.files.len()))
}

pub fn save(root: &Path, text: &str) -> Result<BriefInfo, String> {
    let s = scan(root);
    let meta = read_meta(root);
    let m = BriefMeta { fingerprint: s.fingerprint, edited: true, enhanced: meta.enhanced };
    write(root, text, &m)?;
    Ok(info(text.to_string(), &m, false, s.files.len()))
}

/// One cheap Haiku call (no tools) that writes a short human summary on top of
/// the deterministic brief.
pub fn enhance(root: &Path) -> Result<BriefInfo, String> {
    let current = load(root)?;
    let base = match section(&current.text, "Summary") {
        Some(sum) => current.text.replace(&sum, "").replace("\n\n\n", "\n\n"),
        None => current.text.clone(),
    };
    let prompt = format!(
        "Below is an auto-generated map of a code repository. Write a 3-6 line summary for another AI coding agent: what the project is, how it is organized, and anything non-obvious. Plain markdown bullets, no heading, no preamble.\n\n{base}"
    );
    let summary = run_claude_print(root, &prompt)?;
    let text = with_summary(&base, &summary);
    let meta = read_meta(root);
    let m = BriefMeta { fingerprint: meta.fingerprint, edited: meta.edited, enhanced: true };
    write(root, &text, &m)?;
    Ok(info(text, &m, current.stale, current.files))
}

const SYMBOL_PREFIXES: &[&str] = &[
    "export ", "function ", "async function ", "class ", "abstract class ", "interface ", "type ", "enum ",
    "def ", "async def ", "fn ", "pub fn ", "pub(crate) fn ", "pub async fn ", "async fn ", "struct ",
    "pub struct ", "pub enum ", "trait ", "pub trait ", "impl ", "impl<", "mod ", "pub mod ", "func ",
    "public ", "private ", "protected ", "internal ", "module.exports", "@app.", "@router.", "describe(",
    "it(", "test(", "macro_rules!", "pub const ", "pub static ", "const fn ", "pub type ", "namespace ",
];

/// Cheap structural outline of a file: size, header comment, imports and
/// top-level symbols with line numbers, so an agent can `Read` just the part it
/// needs instead of the whole file.
pub fn file_outline(abs: &Path, rel: &str) -> Result<String, String> {
    let meta = fs::metadata(abs).map_err(|e| format!("cannot read {rel}: {e}"))?;
    if meta.is_dir() {
        let mut names: Vec<String> = fs::read_dir(abs)
            .map_err(|e| e.to_string())?
            .flatten()
            .map(|e| {
                let n = e.file_name().to_string_lossy().to_string();
                if e.file_type().map(|t| t.is_dir()).unwrap_or(false) { format!("{n}/") } else { n }
            })
            .collect();
        names.sort();
        let more = names.len().saturating_sub(120);
        names.truncate(120);
        return Ok(format!("{rel}/ (directory, {} entries)\n{}{}", names.len() + more, names.join("\n"), if more > 0 { format!("\n… +{more}") } else { String::new() }));
    }
    if meta.len() > 4 * 1024 * 1024 {
        return Ok(format!("{rel}: {} bytes — too large to outline; use Grep.", meta.len()));
    }
    let bytes = fs::read(abs).map_err(|e| e.to_string())?;
    if bytes.iter().take(8000).any(|b| *b == 0) {
        return Ok(format!("{rel}: binary file, {} bytes", bytes.len()));
    }
    let text = String::from_utf8_lossy(&bytes);
    let lines: Vec<&str> = text.lines().collect();
    let lang = language(&ext_of(rel)).unwrap_or("text");

    let mut header = Vec::new();
    for l in lines.iter().take(40) {
        let t = l.trim();
        if t.is_empty() || t.starts_with("#!") {
            if header.is_empty() { continue } else { break }
        }
        if t.starts_with("//") || t.starts_with('#') && !t.starts_with("#include") && !t.starts_with("#[") || t.starts_with("/*") || t.starts_with('*') || t.starts_with("\"\"\"") || t.starts_with("--") || t.starts_with("<!--") {
            header.push(truncate(t, 160));
            if header.len() >= 8 { break }
        } else {
            break;
        }
    }

    let mut imports = Vec::new();
    let mut symbols = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        let t = l.trim_start();
        let indent = l.len() - t.len();
        if indent == 0 && (t.starts_with("import ") || t.starts_with("use ") || t.starts_with("from ") || t.starts_with("#include") || t.contains("require(")) {
            imports.push(truncate(t.trim_end(), 100));
            continue;
        }
        if indent <= 4 && SYMBOL_PREFIXES.iter().any(|p| t.starts_with(p)) && symbols.len() < 90 {
            symbols.push(format!("L{}: {}", i + 1, truncate(t.trim_end().trim_end_matches('{').trim_end(), 140)));
        }
    }

    let mut out = format!("{rel} — {} lines, {lang}, {} bytes\n", lines.len(), bytes.len());
    if !header.is_empty() {
        out.push_str(&format!("Header:\n{}\n", header.join("\n")));
    }
    if !imports.is_empty() {
        let n = imports.len();
        imports.truncate(14);
        out.push_str(&format!("Imports ({n}): {}\n", imports.join(" | ")));
    }
    if symbols.is_empty() {
        out.push_str("No top-level symbols detected.\n");
    } else {
        out.push_str("Symbols:\n");
        out.push_str(&symbols.join("\n"));
    }
    Ok(out)
}
