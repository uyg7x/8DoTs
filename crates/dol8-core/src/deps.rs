//! Dependency Error Advisor.
//!
//! Two modes, both lookup-only (the tool never invents an install command
//! and never installs anything):
//!
//!   * Preflight: statically scan the target's imports and refuse to burn a
//!     measured run on a target that will die on a missing module.
//!   * Post-run: parse the child's stderr and name the missing module, the
//!     exact fix from `dol8/data/fixmap.json`, and how many joules the
//!     failed run wasted.
//!
//! If a name is not in the fix database, the advisor says so and prints a
//! search URL — a wrong guess here would be a supply-chain hazard.

use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::OnceLock;

const FIXMAP_JSON: &str = include_str!("../../../dol8/data/fixmap.json");

#[derive(Debug, Clone, Deserialize)]
pub struct FixEntry {
    pub ecosystem: String,
    pub fix: String,
    pub source: String,
}

/// One diagnosed dependency problem, serializable into the report JSON.
#[derive(Debug, Clone)]
pub struct Diagnostic {
    pub error_type: String,
    pub missing: String,
    pub suggested_fix: String,
    pub fix_source: String,
    pub confidence: String, // EXACT (precise match) | SUGGESTED (typo candidate)
    /// Closest known database entry when `confidence` is SUGGESTED.
    pub suggestion: String,
}

impl Diagnostic {
    /// Report-contract JSON. `wasted_energy_j` is what 8DoTs adds that no
    /// other tool does: the joules burned by the run that produced nothing.
    pub fn to_json(&self, wasted_energy_j: f64) -> serde_json::Value {
        serde_json::json!({
            "error_type": self.error_type,
            "missing": self.missing,
            "suggested_fix": self.suggested_fix,
            "fix_source": self.fix_source,
            "confidence": self.confidence,
            "wasted_energy_j": wasted_energy_j,
        })
    }

    /// One MISSING line (or search link when the database cannot help).
    pub fn print_line(&self) {
        if self.suggested_fix.is_empty() {
            println!(
                "MISSING: {} -> not in fix database - search: {}",
                self.missing, self.fix_source
            );
        } else if self.confidence == "SUGGESTED" {
            println!(
                "MISSING: {} -> not in fix database; did you mean '{}'? fix: {} (source: {})",
                self.missing, self.suggestion, self.suggested_fix, self.fix_source
            );
        } else {
            println!(
                "MISSING: {} -> fix: {} (source: {})",
                self.missing, self.suggested_fix, self.fix_source
            );
        }
    }
}

/// Print every diagnostic plus the one-line typosquatting warning.
pub fn print_diagnostics(diags: &[Diagnostic]) {
    for d in diags {
        d.print_line();
    }
    println!(
        "[warn] verify the exact package name before installing - misspellings are a typosquatting risk"
    );
}

// ------------------------------------------------------------- fix database

fn fixmap() -> &'static BTreeMap<String, FixEntry> {
    static MAP: OnceLock<BTreeMap<String, FixEntry>> = OnceLock::new();
    MAP.get_or_init(|| {
        // Optional user override; fall back to the embedded database on any error.
        if let Ok(path) = std::env::var("DOL8_FIXMAP") {
            if let Ok(text) = std::fs::read_to_string(&path) {
                if let Ok(map) = serde_json::from_str::<BTreeMap<String, FixEntry>>(&text) {
                    return map;
                }
                eprintln!("[dol8] warning: {path} is not a valid fixmap; using embedded database");
            } else {
                eprintln!("[dol8] warning: cannot read DOL8_FIXMAP={path}; using embedded database");
            }
        }
        serde_json::from_str(FIXMAP_JSON).expect("embedded fixmap.json must parse")
    })
}

fn search_url(ecosystem: &str, name: &str) -> String {
    match ecosystem {
        "python" => format!("https://pypi.org/search/?q={name}"),
        "node" => format!("https://www.npmjs.com/search?q={name}"),
        "rust" => format!("https://crates.io/search?q={name}"),
        "java" => format!("https://mvnrepository.com/search?q={name}"),
        _ => String::new(),
    }
}

/// Build a diagnostic for a missing module/crate/class: exact fix if the
/// database knows the name, closest known entry if it looks like a typo,
/// otherwise a search link (never an invented command).
fn diag_for_missing(name: &str, ecosystem: &str, error_type: &str) -> Diagnostic {
    let map = fixmap();
    // Java reports dotted class names; crates use `a::b`; take the leaf.
    let leaf = name.rsplit(['.', ':', '/', '\\']).next().unwrap_or(name);
    if let Some(e) = map.get(name).or_else(|| map.get(leaf)) {
        Diagnostic {
            error_type: error_type.into(),
            missing: name.into(),
            suggested_fix: e.fix.clone(),
            fix_source: e.source.clone(),
            confidence: "EXACT".into(),
            suggestion: String::new(),
        }
    } else if let Some((k, e)) = suggest(leaf, map) {
        Diagnostic {
            error_type: error_type.into(),
            missing: name.into(),
            suggested_fix: e.fix.clone(),
            fix_source: e.source.clone(),
            confidence: "SUGGESTED".into(),
            suggestion: k.to_string(),
        }
    } else {
        Diagnostic {
            error_type: error_type.into(),
            missing: name.into(),
            suggested_fix: String::new(),
            fix_source: search_url(ecosystem, leaf),
            confidence: "EXACT".into(),
            suggestion: String::new(),
        }
    }
}

fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut cur = vec![0usize; b.len() + 1];
    for i in 1..=a.len() {
        cur[0] = i;
        for j in 1..=b.len() {
            let cost = if a[i - 1] == b[j - 1] { 0 } else { 1 };
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[b.len()]
}

/// Closest fixmap key within a small edit distance (typo candidate).
pub fn suggest<'a>(name: &str, map: &'a BTreeMap<String, FixEntry>) -> Option<(&'a str, &'a FixEntry)> {
    let lower = name.to_lowercase();
    let cap = (lower.len() / 2).clamp(1, 3);
    let mut best: Option<(usize, &'a str)> = None;
    for k in map.keys() {
        let d = edit_distance(&lower, &k.to_lowercase());
        if d <= cap && d > 0 && best.map_or(true, |(bd, _)| d < bd) {
            best = Some((d, k.as_str()));
        }
    }
    best.and_then(|(_, k)| map.get(k).map(|e| (k, e)))
}

// ------------------------------------------------------------ preflight scan

/// Extract top-level module names from Python `import` / `from` lines.
/// A line-based static scan (not a full AST) — good enough to catch the
/// doomed-run case, and it never executes the target's code.
pub fn scan_python_imports(source: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    let mut in_triple: Option<&str> = None;
    for raw in source.lines() {
        let line = raw.trim();
        // Track triple-quoted blocks so imports inside docstrings are ignored.
        if let Some(q) = in_triple {
            match (line.find(q), line[q.len()..].find(q)) {
                (Some(p), Some(_)) if p > 0 => in_triple = None,
                (Some(_), Some(_)) => in_triple = None,
                (Some(_), None) => in_triple = None,
                _ => {}
            }
            continue;
        }
        if let Some(q) = ["\"\"\"", "'''"].iter().find(|q| line.starts_with(**q)) {
            if !line[q.len()..].contains(*q) {
                in_triple = Some(*q);
            }
            continue;
        }
        if line.starts_with('#') || line.is_empty() {
            continue;
        }
        // Strip a trailing comment, then look at code only.
        let code = line.split('#').next().unwrap_or("").trim();
        let tokens: Vec<&str> = code.split_whitespace().collect();
        if tokens.is_empty() {
            continue;
        }
        if tokens[0] == "import" {
            for part in code["import".len()..].split(',') {
                let name = part.trim().split_whitespace().next().unwrap_or("");
                push_top(&mut found, name);
            }
        } else if tokens[0] == "from" && tokens.len() >= 2 {
            push_top(&mut found, tokens[1]);
        }
    }
    found
}

fn push_top(found: &mut Vec<String>, dotted: &str) {
    if dotted.is_empty() || dotted.starts_with('.') {
        return; // relative import — nothing resolvable to check
    }
    let top = dotted.split('.').next().unwrap_or(dotted);
    if !top.is_empty() && !found.iter().any(|m| m == top) {
        found.push(top.to_string());
    }
}

fn python_bin() -> String {
    std::env::var("PYTHON").unwrap_or_else(|_| {
        if cfg!(windows) { "python".into() } else { "python3".into() }
    })
}

/// Resolve-check module names with the interpreter's own
/// `importlib.util.find_spec`. Returns Err when no usable interpreter
/// exists, so the caller can note "preflight skipped" instead of lying.
fn check_python_modules(mods: &[String]) -> Result<Vec<String>, String> {
    if mods.is_empty() {
        return Ok(vec![]);
    }
    let code = concat!(
        "import importlib.util,sys\n",
        "miss=[]\n",
        "for m in sys.argv[1:]:\n",
        "    try:\n",
        "        if importlib.util.find_spec(m) is None: miss.append(m)\n",
        "    except BaseException: miss.append(m)\n",
        "print(';'.join(miss))\n",
    );
    let out = std::process::Command::new(python_bin())
        .arg("-c")
        .arg(code)
        .args(mods)
        .output()
        .map_err(|e| format!("python interpreter unavailable: {e}"))?;
    if !out.status.success() {
        return Err("python -c find_spec check failed".into());
    }
    let text = String::from_utf8_lossy(&out.stdout);
    Ok(text
        .trim()
        .split(';')
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .collect())
}

/// Resolution result for a Node import: relative/builtin names are skipped.
/// Scoped names (`@scope/pkg/sub`) resolve to `@scope/pkg`.
fn node_top(name: &str) -> String {
    if let Some(rest) = name.strip_prefix('@') {
        if let Some((scope, pkg)) = rest.split_once('/') {
            return format!("@{scope}/{pkg}");
        }
    }
    name.split('/').next().unwrap_or(name).to_string()
}

fn node_module_missing(name: &str, base: &Path) -> bool {
    if name.starts_with('.') || name.starts_with('/') || name.starts_with("node:") {
        return false;
    }
    let top = node_top(name);
    // Walk up from the script directory: node resolves node_modules upward.
    let mut dir = Some(base);
    while let Some(d) = dir {
        if d.join("node_modules").join(&top).exists() {
            return false;
        }
        if let Ok(text) = std::fs::read_to_string(d.join("package.json")) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) {
                for key in ["dependencies", "devDependencies", "optionalDependencies"] {
                    if v[key].get(&top).is_some() {
                        return false;
                    }
                }
            }
        }
        dir = d.parent();
    }
    true
}

/// Extract top-level package names from JS require/import lines.
pub fn scan_node_imports(source: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for raw in source.lines() {
        let line = raw.trim();
        if line.starts_with("//") || line.starts_with('*') || line.starts_with("/*") {
            continue;
        }
        for needle in ["require(", "import(", "from '", "from \""] {
            if let Some(p) = line.find(needle) {
                let rest = &line[p + needle.len()..];
                let quote = rest.chars().next();
                if let Some(q) = quote {
                    if let Some(end) = rest[1..].find(q) {
                        let name = &rest[1..1 + end];
                        if !name.is_empty() {
                            found.push(name.to_string());
                        }
                    }
                }
            }
        }
        // bare `import 'pkg'`
        if line.starts_with("import ") && !line.contains(" from ") {
            let rest = line["import ".len()..].trim();
            let quote = rest.chars().next();
            if let Some(q) = quote {
                if let Some(end) = rest[1..].find(q) {
                    found.push(rest[1..1 + end].to_string());
                }
            }
        }
    }
    found.retain(|n| {
        !n.starts_with('.') && !n.starts_with('/') && !n.starts_with("node:")
    });
    found.sort();
    found.dedup();
    found
}

pub struct PreflightReport {
    pub diagnostics: Vec<Diagnostic>,
    pub skipped_note: Option<String>,
}

/// Statically check a target before a measured run. Python targets are
/// import-scanned and resolved via find_spec; Node targets are checked
/// against node_modules/package.json. Other ecosystems rely on post-run
/// diagnosis (no trustworthy static check exists for them).
pub fn preflight(target: &Path) -> PreflightReport {
    let text = match std::fs::read_to_string(target) {
        Ok(t) => t,
        Err(e) => {
            return PreflightReport {
                diagnostics: vec![],
                skipped_note: Some(format!("preflight skipped: cannot read {}: {e}", target.display())),
            }
        }
    };

    let is_node = matches!(
        target.extension().and_then(|e| e.to_str()),
        Some("js") | Some("mjs") | Some("cjs") | Some("ts")
    );
    let is_python = target.extension().and_then(|e| e.to_str()) == Some("py")
        || target.is_dir();

    if is_node {
        let names = scan_node_imports(&text)
            .into_iter()
            .filter(|n| !n.starts_with('.') && !n.starts_with('/') && !n.starts_with("node:"))
            .filter(|n| node_module_missing(n, target.parent().unwrap_or(target)))
            .collect::<Vec<_>>();
        let diagnostics = names
            .iter()
            .map(|n| diag_for_missing(n, "node", "ModuleNotFoundError (node)"))
            .collect();
        return PreflightReport { diagnostics, skipped_note: None };
    }
    if is_python {
        let mods = scan_python_imports(&text);
        if mods.is_empty() {
            return PreflightReport { diagnostics: vec![], skipped_note: None };
        }
        return match check_python_modules(&mods) {
            Ok(missing) => {
                let diagnostics = missing
                    .iter()
                    .map(|n| diag_for_missing(n, "python", "ModuleNotFoundError"))
                    .collect();
                PreflightReport { diagnostics, skipped_note: None }
            }
            Err(reason) => PreflightReport {
                diagnostics: vec![],
                skipped_note: Some(format!("preflight skipped: {reason}")),
            },
        };
    }
    PreflightReport {
        diagnostics: vec![],
        skipped_note: Some("preflight: no static check for this target type; post-run diagnosis still active".into()),
    }
}

// --------------------------------------------------------- post-run matchers

fn quoted_after<'a>(line: &'a str, needle: &str) -> Option<&'a str> {
    let p = line.find(needle)?;
    let rest = &line[p + needle.len()..];
    let open = rest.find(['\'', '"'])?;
    let q = rest.as_bytes()[open] as char;
    let close = rest[open + 1..].find(q)?;
    Some(&rest[open + 1..open + 1 + close])
}

fn token_after(line: &str, needle: &str) -> Option<String> {
    let p = line.find(needle)?;
    let rest = line[p + needle.len()..].trim_start();
    let end = rest.find(|c: char| c.is_whitespace() || c == ',' || c == ';').unwrap_or(rest.len());
    let tok = &rest[..end];
    if tok.is_empty() { None } else {
        Some(tok.trim_end_matches(['.', ',', ':']).to_string())
    }
}

/// Parse a failed run's stderr into diagnostics. All five ecosystems plus
/// generic loader errors. Lookup-only: no fix is ever invented.
pub fn diagnose_stderr(stderr: &str) -> Vec<Diagnostic> {
    let mut out: Vec<Diagnostic> = Vec::new();
    let mut push = |d: Diagnostic| {
        if !out.iter().any(|x| x.missing == d.missing && x.error_type == d.error_type) {
            out.push(d);
        }
    };
    for line in stderr.lines() {
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        // Python
        if let Some(m) = quoted_after(t, "No module named") {
            let error_type = if t.contains("ModuleNotFoundError") { "ModuleNotFoundError" } else { "ImportError" };
            push(diag_for_missing(m, "python", error_type));
            continue;
        }
        // Node
        if let Some(m) = quoted_after(t, "Cannot find module") {
            push(diag_for_missing(&m.replace("node:", ""), "node", "Cannot find module"));
            continue;
        }
        // Rust: `use of undeclared crate or module `x`` / unresolved import `a::b` / E0432
        if t.contains("use of undeclared crate or module") || t.contains("unresolved import") {
            let name = t.match_indices('`').next().and_then(|(i, _)| {
                t[i + 1..].find('`').map(|e| &t[i + 1..i + 1 + e])
            });
            // `a::b::c` -> the missing thing is the crate/module `a`
            let name = name
                .unwrap_or("")
                .split("::")
                .next()
                .unwrap_or("")
                .to_string();
            push(diag_for_missing(&name, "rust", "E0432 unresolved import"));
            continue;
        }
        // Java
        if let Some(m) = token_after(t, "ClassNotFoundException:") {
            push(diag_for_missing(&m, "java", "ClassNotFoundException"));
            continue;
        }
        if let Some(m) = token_after(t, "NoClassDefFoundError:") {
            push(diag_for_missing(&m, "java", "NoClassDefFoundError"));
            continue;
        }
        // Generic loader errors
        if t.contains("error while loading shared libraries:") {
            if let Some(m) = token_after(t, "error while loading shared libraries:") {
                push(Diagnostic {
                    error_type: "SharedLibraryError".into(),
                    missing: m,
                    suggested_fix: String::new(),
                    fix_source: String::new(),
                    confidence: "EXACT".into(),
                    suggestion: String::new(),
                });
            }
            continue;
        }
        if let Some(m) = quoted_after(t, "while importing") {
            if t.contains("DLL load failed") {
                push(Diagnostic {
                    error_type: "DLL load failed".into(),
                    missing: m.to_string(),
                    suggested_fix: String::new(),
                    fix_source: search_url("python", &m),
                    confidence: "EXACT".into(),
                    suggestion: String::new(),
                });
            }
            continue;
        }
        if t.contains("command not found") {
            if let Some(m) = t.split(':').next().map(|s| s.trim().to_string()) {
                if !m.is_empty() {
                    push(Diagnostic {
                        error_type: "command not found".into(),
                        missing: m,
                        suggested_fix: String::new(),
                        fix_source: String::new(),
                        confidence: "EXACT".into(),
                        suggestion: String::new(),
                    });
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    // ---- python import scan ----
    #[test]
    fn scan_python_basic() {
        let src = "import os, sys\nimport pandas as pd\nfrom numpy.linalg import norm\nimport a.b.c\n";
        assert_eq!(scan_python_imports(src), vec!["os", "sys", "pandas", "numpy", "a"]);
    }
    #[test]
    fn scan_python_ignores_comments_and_strings() {
        let src = "# import fake\ntext = \"import fake\"\n'''\nimport also_fake\n'''\nimport real\n";
        assert_eq!(scan_python_imports(src), vec!["real"]);
    }
    #[test]
    fn scan_python_skips_relative() {
        let src = "from . import x\nfrom ..pkg import y\nimport os\n";
        assert_eq!(scan_python_imports(src), vec!["os"]);
    }

    // ---- fixmap lookup rules ----
    #[test]
    fn fixmap_lookup_only_exact() {
        let d = diag_for_missing("pandas", "python", "ModuleNotFoundError");
        assert_eq!(d.suggested_fix, "pip install pandas");
        assert_eq!(d.confidence, "EXACT");
    }
    #[test]
    fn unknown_module_gets_search_link_not_invented_fix() {
        let d = diag_for_missing("definitely_not_real_pkg", "python", "ModuleNotFoundError");
        assert!(d.suggested_fix.is_empty());
        assert_eq!(d.fix_source, "https://pypi.org/search/?q=definitely_not_real_pkg");
    }
    #[test]
    fn typo_gets_suggestion() {
        let d = diag_for_missing("pandass", "python", "ModuleNotFoundError");
        assert_eq!(d.confidence, "SUGGESTED");
        assert!(d.suggested_fix.contains("pip install pandas"));
    }
    #[test]
    fn fixmap_embedded_db_parses() {
        assert!(!fixmap().is_empty());
        assert!(fixmap().contains_key("express"));
    }

    // ---- post-run stderr matchers, all 5 ecosystems + generic ----
    #[test]
    fn stderr_python_modulenotfound() {
        let d = diagnose_stderr("Traceback (most recent call last):\n  File \"app.py\", line 1\nModuleNotFoundError: No module named 'pandas'");
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].missing, "pandas");
        assert_eq!(d[0].error_type, "ModuleNotFoundError");
    }
    #[test]
    fn stderr_python_importerror() {
        let d = diagnose_stderr("ImportError: No module named 'yaml'");
        assert_eq!(d[0].missing, "yaml");
        assert_eq!(d[0].error_type, "ImportError");
    }
    #[test]
    fn stderr_node() {
        let d = diagnose_stderr("Error: Cannot find module 'express'");
        assert_eq!(d[0].missing, "express");
        assert_eq!(d[0].suggested_fix, "npm install express");
    }
    #[test]
    fn stderr_rust_undeclared_crate() {
        let d = diagnose_stderr("error[E0432]: unresolved import `serde`\nuse of undeclared crate or module `serde`");
        assert_eq!(d[0].missing, "serde");
        assert_eq!(d[0].error_type, "E0432 unresolved import");
    }
    #[test]
    fn stderr_java() {
        let d = diagnose_stderr("Exception in thread \"main\" java.lang.NoClassDefFoundError: com/example/Foo");
        assert_eq!(d[0].missing, "com/example/Foo");
        assert_eq!(d[0].error_type, "NoClassDefFoundError");
    }
    #[test]
    fn stderr_generic_shared_library() {
        let d = diagnose_stderr("python: error while loading shared libraries: libmagic.so.1: cannot open shared object file");
        assert_eq!(d[0].missing, "libmagic.so.1");
        assert_eq!(d[0].error_type, "SharedLibraryError");
    }
    #[test]
    fn stderr_clean_is_empty() {
        assert!(diagnose_stderr("all good\nexit 0").is_empty());
    }

    // ---- real interpreter checks (skipped when no python is present) ----
    #[test]
    fn find_spec_resolves_stdlib_and_flags_missing() {
        let r = check_python_modules(&["os".into(), "definitely_not_a_module_xyz".into()]);
        match r {
            Ok(missing) => assert_eq!(missing, vec!["definitely_not_a_module_xyz"]),
            Err(_) => { /* no interpreter on this machine; nothing to assert */ }
        }
    }

    #[test]
    fn preflight_catches_missing_import_in_fixture() {
        let dir = std::env::temp_dir().join(format!("dol8_dep_test_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let script = dir.join("broken.py");
        std::fs::write(&script, "import os\nimport definitely_not_a_module_xyz\nprint(os.getcwd())\n").unwrap();
        let rep = preflight(&script);
        std::fs::remove_file(&script).ok();
        match rep.skipped_note {
            None => {
                assert_eq!(rep.diagnostics.len(), 1);
                assert_eq!(rep.diagnostics[0].missing, "definitely_not_a_module_xyz");
            }
            Some(_) => { /* no interpreter; preflight honestly skipped */ }
        }
    }
}
