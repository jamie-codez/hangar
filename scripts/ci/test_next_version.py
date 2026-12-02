"""Tests for next_version.py: the conventional-commit rules and the version bumps.

    python3 -m unittest scripts/ci/test_next_version.py
"""
import importlib.util
import os
import pathlib
import subprocess
import tempfile
import unittest

HERE = pathlib.Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("next_version", HERE / "next_version.py")
nv = importlib.util.module_from_spec(spec)
spec.loader.exec_module(nv)


class Parse(unittest.TestCase):
    def test_type_scope_and_description(self):
        self.assertEqual(nv.parse("feat(ui): add the overview"), ("feat", "ui", "add the overview", False))

    def test_bang_marks_a_breaking_change(self):
        self.assertTrue(nv.parse("feat!: drop the old socket")[3])
        self.assertTrue(nv.parse("fix(cli)!: rename the command")[3])

    def test_footer_marks_a_breaking_change(self):
        self.assertTrue(nv.parse("feat: new engine", "details\n\nBREAKING CHANGE: the socket moved")[3])
        self.assertTrue(nv.parse("feat: new engine", "BREAKING-CHANGE: the socket moved")[3])

    def test_a_plain_subject_has_no_type(self):
        kind, scope, desc, breaking = nv.parse("Kiri: CronJobs in the overview")
        self.assertIsNone(kind)
        self.assertFalse(breaking)


class Bumps(unittest.TestCase):
    def test_each_releasable_type(self):
        self.assertEqual(nv.next_version((1, 2, 3), [("feat: x", "")]), (1, 3, 0))
        self.assertEqual(nv.next_version((1, 2, 3), [("fix: x", "")]), (1, 2, 4))
        self.assertEqual(nv.next_version((1, 2, 3), [("perf: x", "")]), (1, 2, 4))
        self.assertEqual(nv.next_version((1, 2, 3), [("revert: x", "")]), (1, 2, 4))

    def test_breaking_is_a_major_bump_and_resets_the_rest(self):
        self.assertEqual(nv.next_version((1, 2, 3), [("feat!: x", "")]), (2, 0, 0))

    def test_the_largest_bump_wins(self):
        commits = [("fix: a", ""), ("feat: b", ""), ("fix: c", "")]
        self.assertEqual(nv.next_version((0, 1, 0), commits), (0, 2, 0))

    def test_non_releasing_commits_release_nothing(self):
        commits = [("ci: workflow", ""), ("docs: readme", ""), ("chore: deps", ""), ("refactor: x", ""), ("test: y", ""), ("Kiri: old", "")]
        self.assertIsNone(nv.next_version((0, 1, 0), commits))

    def test_no_commits_release_nothing(self):
        self.assertIsNone(nv.next_version((0, 1, 0), []))


class Notes(unittest.TestCase):
    def test_groups_the_releasable_commits(self):
        text = nv.notes("0.2.0", [("feat(ui): overview", ""), ("fix: crash", ""), ("ci: x", ""), ("feat!: socket", "")])
        self.assertIn("# Hangar 0.2.0", text)
        self.assertIn("## Breaking changes", text)
        self.assertIn("- **ui**: overview", text)
        self.assertIn("## Fixes", text)
        self.assertNotIn("ci: x", text)


class Repository(unittest.TestCase):
    """The git side, on a throwaway repository."""

    def git(self, repo, *args):
        subprocess.run(["git", "-C", repo, *args], check=True, capture_output=True, text=True)

    def commit(self, repo, subject):
        path = pathlib.Path(repo, "f.txt")
        path.write_text(subject + "\n" + os.urandom(4).hex())
        self.git(repo, "add", "f.txt")
        self.git(repo, "commit", "-q", "-m", subject)

    def run_script(self, repo, *extra):
        return subprocess.run(["python3", str(HERE / "next_version.py"), "--repo", repo, *extra], capture_output=True, text=True)

    def new_repo(self):
        repo = tempfile.mkdtemp()
        self.git(repo, "init", "-q", "-b", "main")
        self.git(repo, "config", "user.email", "ci@example.invalid")
        self.git(repo, "config", "user.name", "ci")
        return repo

    def test_first_release_comes_from_all_history(self):
        repo = self.new_repo()
        self.commit(repo, "Kiri: old history")
        self.commit(repo, "feat: first feature")
        out = self.run_script(repo)
        self.assertEqual(out.stdout.strip(), "0.1.0")

    def test_the_bump_starts_from_the_last_tag(self):
        repo = self.new_repo()
        self.commit(repo, "feat: a")
        self.git(repo, "tag", "v0.1.0")
        self.commit(repo, "fix: b")
        self.commit(repo, "feat!: c")
        out = self.run_script(repo)
        self.assertEqual(out.stdout.strip(), "1.0.0")

    def test_no_releasable_commit_prints_nothing(self):
        repo = self.new_repo()
        self.commit(repo, "feat: a")
        self.git(repo, "tag", "v0.1.0")
        self.commit(repo, "ci: only this")
        out = self.run_script(repo)
        self.assertEqual(out.returncode, 0)
        self.assertEqual(out.stdout.strip(), "")

    def test_writes_notes_and_github_output(self):
        repo = self.new_repo()
        self.commit(repo, "feat: a")
        notes_file = pathlib.Path(repo, "notes.md")
        out_file = pathlib.Path(repo, "out.txt")
        self.run_script(repo, "--notes", str(notes_file), "--github-output", str(out_file))
        self.assertIn("# Hangar 0.1.0", notes_file.read_text())
        self.assertEqual(out_file.read_text(), "version=0.1.0\ntag=v0.1.0\n")


if __name__ == "__main__":
    unittest.main()
