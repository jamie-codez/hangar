#!/usr/bin/env python3
"""The next release version, from the conventional commits since the last tag.

    scripts/ci/next_version.py [--repo DIR] [--notes FILE] [--github-output FILE]

Reads `git log` from the last `vX.Y.Z` tag to HEAD (or all history when there
is no tag yet):

- a `BREAKING CHANGE:` footer or a `!` after the type (`feat!:`) → major;
- `feat:` → minor;
- `fix:`, `perf:` and `revert:` → patch;
- anything else (`ci:`, `docs:`, `chore:`, `refactor:`, `test:`, plain
  subjects) releases nothing on its own.

Prints the version to stdout, or nothing when no commit calls for a release.
`--notes` writes the release notes (Markdown) for that version, and
`--github-output` writes `version=` and `tag=` lines for a workflow step.
"""
import argparse
import re
import subprocess
import sys

HEADER = re.compile(r"^(?P<type>[a-z]+)(?:\((?P<scope>[^)]*)\))?(?P<bang>!)?: (?P<desc>.+)$")
TAG = re.compile(r"^v(\d+)\.(\d+)\.(\d+)$")
RANK = {"major": 3, "minor": 2, "patch": 1}
SECTIONS = [("breaking", "Breaking changes"), ("feat", "Features"), ("fix", "Fixes"), ("perf", "Performance"), ("revert", "Reverts")]


def parse(subject, body=""):
    """(type, scope, description, breaking) for one commit; type None for a plain subject."""
    m = HEADER.match(subject.strip())
    breaking = bool(re.search(r"^BREAKING[ -]CHANGE:", body, re.M))
    if not m:
        return None, None, subject.strip(), breaking
    breaking = breaking or bool(m.group("bang"))
    return m.group("type"), m.group("scope"), m.group("desc"), breaking


def bump_for(kind, breaking):
    if breaking:
        return "major"
    return {"feat": "minor", "fix": "patch", "perf": "patch", "revert": "patch"}.get(kind)


def next_version(current, commits):
    """`current` is (major, minor, patch); `commits` are (subject, body) pairs, newest first."""
    best = None
    for subject, body in commits:
        kind, _, _, breaking = parse(subject, body)
        b = bump_for(kind, breaking)
        if b and (best is None or RANK[b] > RANK[best]):
            best = b
    if best is None:
        return None
    major, minor, patch = current
    if best == "major":
        return (major + 1, 0, 0)
    if best == "minor":
        return (major, minor + 1, 0)
    return (major, minor, patch + 1)


def notes(version, commits):
    """Markdown release notes: the releasable commits grouped by kind."""
    groups = {key: [] for key, _ in SECTIONS}
    for subject, body in commits:
        kind, scope, desc, breaking = parse(subject, body)
        if breaking:
            groups["breaking"].append((scope, desc))
        if kind in groups:
            groups[kind].append((scope, desc))
    lines = [f"# Hangar {version}", ""]
    for key, title in SECTIONS:
        items = groups[key]
        if not items:
            continue
        lines += [f"## {title}", ""]
        for scope, desc in items:
            lines.append(f"- {'**' + scope + '**: ' if scope else ''}{desc}")
        lines.append("")
    lines += ["Installers and packages are listed below with their SHA-256 sums.", ""]
    return "\n".join(lines)


def git(repo, *args):
    return subprocess.run(["git", "-C", repo, *args], check=True, capture_output=True, text=True).stdout


def last_tag(repo):
    tags = git(repo, "tag", "--list", "v*", "--merged", "HEAD").split()
    best = None
    for t in tags:
        m = TAG.match(t)
        if m:
            v = tuple(int(x) for x in m.groups())
            if best is None or v > best[0]:
                best = (v, t)
    return best


def commits_since(repo, tag):
    rev = f"{tag}..HEAD" if tag else "HEAD"
    raw = git(repo, "log", "--format=%s%x1f%b%x1e", rev)
    out = []
    for rec in raw.split("\x1e"):
        rec = rec.strip("\n")
        if not rec:
            continue
        subject, _, body = rec.partition("\x1f")
        out.append((subject.strip(), body))
    return out


def main(argv=None):
    ap = argparse.ArgumentParser()
    ap.add_argument("--repo", default=".")
    ap.add_argument("--notes")
    ap.add_argument("--github-output")
    args = ap.parse_args(argv)
    found = last_tag(args.repo)
    current = found[0] if found else (0, 0, 0)
    commits = commits_since(args.repo, found[1] if found else None)
    new = next_version(current, commits)
    if new is None:
        return 0
    version = ".".join(str(x) for x in new)
    print(version)
    if args.notes:
        with open(args.notes, "w", encoding="utf-8") as f:
            f.write(notes(version, commits))
    if args.github_output:
        with open(args.github_output, "a", encoding="utf-8") as f:
            f.write(f"version={version}\ntag=v{version}\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
