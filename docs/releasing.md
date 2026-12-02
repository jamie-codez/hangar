# Releasing Hangar

A release is made from the commits on `main`. Write the commit subjects in the
conventional form and the workflow does the rest.

## Commit messages

```
type(scope): short description
```

| Type | Release | Example |
|------|---------|---------|
| `feat` | minor (0.1.0 → 0.2.0) | `feat(ui): show the Kubernetes CronJobs` |
| `fix`, `perf`, `revert` | patch (0.1.0 → 0.1.1) | `fix(engine): keep ports after a restart` |
| `feat!`, `fix!`, or a `BREAKING CHANGE:` footer | major (0.1.0 → 1.0.0) | `feat!: rename the socket to /run/hangar` |
| `ci`, `docs`, `chore`, `refactor`, `test`, `style`, `build` | none | `docs: explain the socket` |

A breaking change goes in the body as a footer:

```
feat(cli): rename the command

BREAKING CHANGE: `kiri` is now `hangar`; update your scripts.
```

Subjects that don't follow the form (`Kiri: …`, `Rename …`) release nothing on
their own. Only the conventional commits since the last `vX.Y.Z` tag count.

The first release counts all of history from the first commit, so it is the
lowest version that the commits call for.

## What runs

`.github/workflows/release.yml` runs on every push to `main`:

1. **Next version**: `scripts/ci/next_version.py` reads the commits since the
   last `v*` tag and prints the next version. Nothing releasable → the run stops.
2. **Guest kernel** (Apple silicon VM): built with docker and cached by its
   inputs (`scripts/ci/guest-cache.sh`).
3. **Linux**: `.deb` and `.rpm` for x86-64 and arm64 (`scripts/ci/linux-build.sh`),
   the AppImage (`packaging/linux/appimage.sh`), and the install tests
   (`packaging/linux/test.sh`).
4. **macOS**: `Hangar.app`, the `.dmg` and the `.pkg` (Apple silicon).
5. **Windows**: the `.msi` (WiX, `cargo xtask msi`) and the `.exe` bootstrapper
   around it (`installer/windows/bundle.wxs`).
6. **Release**: tags the commit `vX.Y.Z`, publishes the release with the notes
   made from the same commits, and attaches every file with a `SHA256SUMS` list.

Run it by hand with **Actions → Release → Run workflow**. Without `publish` it
builds everything and keeps the files as the run's artifacts; with `publish` on,
it tags and publishes like a push does.

## Not yet

- Signing and notarization: the macOS builds are ad-hoc signed, and the Windows
  installers are unsigned. Users will see the Gatekeeper and SmartScreen prompts.
- Intel Macs: the `.dmg` is Apple silicon only.
- Windows on Arm: only x86-64 is built.
