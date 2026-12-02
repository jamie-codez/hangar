//! The Workspace: the Dockerfiles, Compose files, Kubernetes manifests and
//! Terraform files the page edits. They are kept in a folder of Hangar's own
//! (`workspace/` under its state folder), and a file's name says what it is.
//! The actions run them: Compose starts the project, Dockerfile builds an image,
//! a manifest is applied to the node, and Terraform's validate, plan and fmt
//! run with the terraform on this Mac. Each answer is an event the page reads.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};

use super::{emit, tr};
use crate::{client, kube_api};

/// Output past this is cut: a plan can print a great deal.
const OUTPUT_MAX: usize = 200 * 1024;

fn root() -> io::Result<PathBuf> {
    let dir = super::state_dir().ok_or_else(|| io::Error::other("no state folder"))?.join("workspace");
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// A file's name: letters, digits, dots, dashes and underscores, no path, no leading dot.
fn valid(name: &str) -> bool {
    !name.is_empty() && name.len() <= 80 && !name.starts_with('.') && !name.contains("..") && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

fn path_of(name: &str) -> io::Result<PathBuf> {
    if !valid(name) {
        return Err(io::Error::other("a file name is letters, digits, dots, dashes and underscores"));
    }
    Ok(root()?.join(name))
}

fn event(action: &str, body: Value) -> String {
    let mut v = json!({"type": "workspace", "action": action, "ok": true});
    for (k, val) in body.as_object().into_iter().flatten() {
        v[k] = val.clone();
    }
    v.to_string()
}

fn failed(action: &str, name: &str, e: impl std::fmt::Display) -> String {
    json!({"type": "workspace", "action": action, "name": name, "ok": false, "error": e.to_string()}).to_string()
}

/// The page's `workspace` commands. Runs take a while, so they go to a thread.
pub fn handle(action: &str, value: &Value) {
    let name = value["name"].as_str().unwrap_or("").to_owned();
    match action {
        "list" => emit(list()),
        "read" => emit(match path_of(&name).and_then(|p| fs::read_to_string(p)) {
            Ok(text) => event("read", json!({"name": name, "text": text})),
            Err(e) => failed("read", &name, e),
        }),
        "write" => {
            let text = value["text"].as_str().unwrap_or("").to_owned();
            emit(match path_of(&name).and_then(|p| fs::write(p, text)) {
                Ok(()) => event("write", json!({"name": name})),
                Err(e) => failed("write", &name, e),
            });
        }
        "create" => emit(match path_of(&name).and_then(|p| {
            if p.exists() {
                return Err(io::Error::other(format!("{name} is already here")));
            }
            fs::write(p, "")
        }) {
            Ok(()) => event("create", json!({"name": name})),
            Err(e) => failed("create", &name, e),
        }),
        "delete" => emit(match path_of(&name).and_then(|p| fs::remove_file(p)) {
            Ok(()) => event("delete", json!({"name": name})),
            Err(e) => failed("delete", &name, e),
        }),
        "run" => {
            let cmd = value["cmd"].as_str().unwrap_or("").to_owned();
            std::thread::spawn(move || emit(run(&name, &cmd)));
        }
        _ => {}
    }
}

fn list() -> String {
    match root().and_then(|d| fs::read_dir(d)) {
        Ok(entries) => {
            let mut names: Vec<String> = entries.filter_map(|e| e.ok()).filter(|e| e.path().is_file()).filter_map(|e| e.file_name().into_string().ok()).collect();
            names.sort();
            event("list", json!({"files": names.iter().map(|n| json!({"name": n})).collect::<Vec<_>>()}))
        }
        Err(e) => json!({"type": "workspace", "action": "list", "ok": false, "error": e.to_string()}).to_string(),
    }
}

/// Runs one action on a file and answers with what it printed.
fn run(name: &str, cmd: &str) -> String {
    let result = (|| -> io::Result<String> {
        let path = path_of(name)?;
        let dir = root()?;
        let stem: String = name.split('.').next().unwrap_or("app").to_ascii_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
        match cmd {
            "compose-up" => docker(&["compose", "-f", &path.to_string_lossy(), "-p", &stem, "up", "-d"]),
            "build" => docker(&["build", "-f", &path.to_string_lossy(), "-t", &format!("{stem}:latest"), &dir.to_string_lossy()]),
            "apply" => {
                let text = fs::read_to_string(&path)?;
                kube_api::run(kube_api::apply(&text)).map(|m| format!("{m}\n")).map_err(io::Error::other)
            }
            "tf-validate" => terraform(&dir, &["validate", "-no-color"]),
            "tf-plan" => terraform(&dir, &["plan", "-no-color"]),
            "tf-fmt" => terraform(&dir, &["fmt", "-no-color"]),
            _ => Err(io::Error::other(format!("{cmd} isn't an action"))),
        }
    })();
    match result {
        Ok(output) => event("run", json!({"name": name, "cmd": cmd, "ok": true, "output": clip(output)})),
        Err(e) => json!({"type": "workspace", "action": "run", "name": name, "cmd": cmd, "ok": false, "error": e.to_string()}).to_string(),
    }
}

fn clip(mut s: String) -> String {
    if s.len() > OUTPUT_MAX {
        let mut cut = OUTPUT_MAX;
        while !s.is_char_boundary(cut) {
            cut -= 1;
        }
        s.truncate(cut);
        s.push_str("\n… (cut)");
    }
    s
}

/// The docker CLI Hangar ships, on Hangar's own socket: the same engine as the rest of the page.
fn docker(args: &[&str]) -> io::Result<String> {
    let cli = client::docker_cli().ok_or_else(|| io::Error::other(tr("no docker CLI found (Hangar.app bundles one)")))?;
    let out = Command::new(cli).env("DOCKER_HOST", format!("unix://{}", client::socket()?.display())).env_remove("DOCKER_CONTEXT").args(args).output()?;
    collect(out, args)
}

/// Terraform, if this Mac has it: `terraform -chdir=<folder> <args>`.
fn terraform(dir: &Path, args: &[&str]) -> io::Result<String> {
    let bin = which("terraform").ok_or_else(|| io::Error::other(tr("Terraform isn't installed. Get it from terraform.io, or run: brew install terraform")))?;
    let chdir = format!("-chdir={}", dir.display());
    let out = Command::new(bin).arg(chdir).args(args).output()?;
    collect(out, args)
}

fn which(name: &str) -> Option<PathBuf> {
    std::env::var_os("PATH")?.to_string_lossy().split(':').map(|d| Path::new(d).join(name)).find(|p| p.is_file())
}

/// What a command printed (stdout, then stderr), or why it failed: its output's last lines.
fn collect(out: std::process::Output, args: &[&str]) -> io::Result<String> {
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    if out.status.success() {
        Ok(if text.trim().is_empty() { format!("{} done\n", args.first().unwrap_or(&"command")) } else { text })
    } else {
        Err(io::Error::other(text.trim().lines().rev().take(12).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_name_cannot_leave_the_folder() {
        assert!(valid("compose.yaml") && valid("Dockerfile.web") && valid("main.tf"));
        assert!(!valid("../secret") && !valid("a/b") && !valid(".hidden") && !valid("") && !valid("a..b") && !valid("with space"));
    }

    #[test]
    fn long_output_is_cut_on_a_character_boundary() {
        let s = "é".repeat(OUTPUT_MAX);
        let c = clip(s);
        assert!(c.ends_with("(cut)") && c.len() <= OUTPUT_MAX + 16);
    }
}
