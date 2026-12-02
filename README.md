<div align="center">

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="brand/logo/hangar-horizontal-dark.svg">
    <img src="brand/logo/hangar-horizontal-light.svg" alt="Hangar" width="300">
  </picture>
</p>

<h1>Hangar: a tiny, fast container runtime for macOS, Windows and Linux</h1>

<p>Docker Desktop is slow to start and heavy when idle. Hangar is a lightweight replacement written in Rust. It runs your Docker images and works with the <code>docker</code> CLI, Compose and buildx you already use.</p>

<p align="center">
  <a href="https://github.com/jamie-codez/hangar/actions/workflows/ui-tests.yml?query=branch%3Amain"><img src="https://img.shields.io/github/actions/workflow/status/jamie-codez/hangar/ui-tests.yml?branch=main&style=for-the-badge&label=CI" alt="CI status"></a>
  <a href="https://github.com/jamie-codez/hangar/releases/latest"><img src="https://img.shields.io/github/v/release/jamie-codez/hangar?style=for-the-badge&label=release&color=2f6feb" alt="Latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-Apache%202.0-blue.svg?style=for-the-badge" alt="Apache 2.0 License"></a>
  <a href="https://discord.gg/K5A8wuqcC"><img src="https://img.shields.io/badge/Discord-Join%20Us-5865F2?style=for-the-badge&logo=discord&logoColor=white" alt="Discord"></a>
  <a href="crates/kiri/src/ui/lang"><img src="https://img.shields.io/badge/languages-42-2ea043?style=for-the-badge" alt="42 languages"></a>
</p>

<p align="center">
  <strong>
    <a href="#quick-start">Quickstart</a> ·
    <a href="https://docs.runkiri.com">Docs</a> ·
    <a href="docs/features.md">Features</a> ·
    <a href="https://runkiri.com/releases/">Download</a> ·
    <a href="SECURITY.md">Security</a> ·
    <a href="README.zh-CN.md">简体中文</a>
  </strong>
</p>

<p align="center">
  <img src="docs/images/kiri-window.png" alt="The Hangar window, showing containers grouped by Compose project with their state, ports, local domains and size" width="900">
</p>

</div>

---

## Before you begin

Make sure you have one of:

- macOS 14 or later, on Apple silicon or Intel
- Windows 10 or 11 with WSL 2, on x86-64 or Arm
- Linux (Ubuntu, Fedora and others)

## Step 1: Install and start Hangar

Download the installer for your system from the [releases page](https://github.com/jamie-codez/hangar/releases):

| Platform | Get it |
|----------|--------|
| macOS 14+ (Apple silicon or Intel) | `.dmg` from the [releases page](https://github.com/jamie-codez/hangar/releases) |
| Windows 10 and 11 (x86-64 or Arm, through WSL 2) | `.msi` from the [releases page](https://github.com/jamie-codez/hangar/releases) |
| Linux (Ubuntu, Fedora and others) | `.deb` or `.rpm` from the [releases page](https://github.com/jamie-codez/hangar/releases) |

The first time you open Hangar, it sets up a `hangar` Docker context. Hangar updates itself, and checks each new release's signature first.

Then run your first container:

```bash
docker --context hangar run --rm alpine echo hello
```

---

## Table of Contents

- [Before you begin](#before-you-begin)
- [Install and start Hangar](#step-1-install-and-start-kiri)
- [Why Hangar?](#why-kiri)
- [Quick Start](#quick-start)
- [Features](#features)
- [Docker commands](#docker-commands)
- [Benchmarks](#benchmarks)
- [Comparison](#comparison)
- [How Hangar Works](#how-kiri-works)
- [Documentation](#documentation)
- [Roadmap](#roadmap)
- [Community](#community)
- [Security](#security)
- [License](#license)

---

## Why Hangar?

Hangar runs containers in one small Linux VM (or straight on the kernel on
Linux) and speaks the Docker Engine API, so your tools just work. The name
comes from the Igbo word *ntakịrị*, "small".

- **Fast**: a container starts and exits in about 2.5 ms through the Docker API. That's around 80 times faster than Docker Desktop.
- **Light**: the VM sleeps after 60 s idle, the daemon stays at about 15 MB, and it wakes in about 0.15 s.
- **Compatible**: `docker`, Compose, buildx, `docker login` and amd64 images through Rosetta.
- **Local domains**: `http://<name>.hangar.local`, with HTTPS from Hangar's own certificate authority.
- **More than containers**: a one-command Kubernetes cluster and Linux machines.
- **A native window** for containers, images, volumes and networks, plus a menu bar item.
- **In your language**: the window comes in 42 languages, on macOS, Windows and Linux alike.

---

## Quick Start

```sh
docker --context hangar run --rm alpine echo hello
docker --context hangar compose up -d
hangar k8s start                      # single-node Kubernetes as the `hangar` kubectl context
hangar machine create dev --distro ubuntu && hangar machine shell dev
hangar import                         # bring images, volumes and containers over from OrbStack or Docker Desktop
```

Docker's commands also work as `hangar` commands (`hangar run`, `hangar ps`,
`hangar compose up`, and so on), and always target Hangar.

---

## Features

| Area | What you get |
|------|--------------|
| **Containers** | The full lifecycle: `run`, `exec`, `logs`, `attach`, `stop`, `kill`, `restart`, `pause`, `update`, `stats`, `top`, `diff`, `export`, `commit` and `cp` both ways. Records survive a daemon restart. |
| **Limits and security** | `--memory`, `--cpus`, `--pids-limit`, `--shm-size`. Docker's default capabilities and a default seccomp filter, `--cap-add`/`--cap-drop`, `--privileged`, `--read-only`, `no-new-privileges`. |
| **Networking** | A default bridge, user networks with DNS by name and alias, `-p`/`-P` for TCP and UDP, `--network host\|none\|container:<name>`, IPAM (`--subnet`, `--gateway`, `--ip`), IPv6, `host.docker.internal`. |
| **Local domains** | `http://<name>.hangar.local` for every container and `<service>.<project>.hangar.local` for Compose, with HTTPS from Hangar's own certificate authority. |
| **Storage** | Named and anonymous volumes, bind mounts of host paths, `--tmpfs`, `--mount`. |
| **Images** | `pull`, `push`, `tag`, `save`, `load`, `history`, `search`, with `docker login` credentials. amd64 images run through Rosetta on Apple silicon. |
| **Builds** | `docker build` and `buildx build` through BuildKit, which stops when idle. |
| **Compose** | `up`, `down`, `ps`, `logs`, `exec`, multiple networks, events. Projects are grouped in the window. |
| **Kubernetes** | `hangar k8s start`: a single-node k3s cluster, ready in about 20 s, as the `hangar` kubectl context. LoadBalancer services are published on `localhost`. |
| **Linux machines** | `hangar machine create dev --distro ubuntu`: your user, sudo and your home folder at the same path, with systemd if you want it. |
| **Share** | `hangar share 3000` puts a local port or a container on the internet. |
| **USB devices (beta)** | Hand a serial adapter, a Zigbee stick or a development board to your containers. |
| **Memory** | A balloon gives unused memory back while running, and the VM sleeps after 60 s idle. |
| **The window** | Containers, images, volumes and networks, each container with live logs, a command line and its files. A menu bar item shows what's running. |
| **Import** | `hangar import` brings images, volumes and containers over from OrbStack or Docker Desktop. |
| **Updates** | Hangar updates itself after checking each release's SHA-256 and signature. |

Every flag and the known issues are in **[docs/features.md](docs/features.md)**.

---

## Docker commands

Hangar speaks the Docker Engine API, so the `docker` CLI you already have works
against it. Pick the context once and nothing else changes:

```bash
docker context use hangar
```

| Area | Commands that work |
|------|--------------------|
| Containers | `run` `create` `start` `stop` `kill` `restart` `rm` `exec` `logs` `attach` `wait` `rename` `pause` `unpause` `update` `stats` `top` `diff` `export` `commit` `cp` `ps` `inspect` `container prune` |
| Images | `pull` `push` `tag` `images` `rmi` `save` `load` `history` `search` `login` `image prune` |
| Builds | `build` `buildx build` |
| Networks | `network create` `ls` `rm` `inspect` `connect` `disconnect` |
| Volumes | `volume create` `ls` `rm` `inspect` `prune` |
| Compose | `compose up` `down` `ps` `logs` `exec` |
| System | `system df` `events` `info` `version` |

The same commands work as `hangar` commands and always target Hangar:

```bash
hangar run -d --name web -p 8080:80 nginx     # then open http://web.hangar.local
hangar ps
hangar logs -f web
hangar exec -it web sh
hangar compose up -d
hangar build -t myapp .
```

Hangar's own commands:

| Command | What it does |
|---------|--------------|
| `hangar start` | Start Hangar again after a Stop, as Start in the window does |
| `hangar k8s start \| stop \| status [--json] \| delete` | A single-node Kubernetes cluster |
| `hangar machine create NAME [--distro D] \| list [--json] \| shell NAME \| stop \| delete NAME` | Linux machines |
| `hangar share PORT\|CONTAINER [--name N]` | Share a local port or container on the internet |
| `hangar import [orbstack \| desktop-linux]` | Bring images, volumes and containers over |
| `hangar domains [set --http N --https N \| reset] [--json]` | The ports local domains answer on |
| `hangar usb [list [--json]] \| attach DEVICE \| detach DEVICE` | USB devices for containers (beta) |
| `hangar build-with [docker \| hangar]` | Which builder `docker build` uses |
| `hangar update [--check]` | Install the newest release |
| `hangar doctor [--json]` | Whether Hangar works here, one line per part, and what to run when one doesn't |
| `hangar diag logs \| report` | Logs, and a report file to send with a bug |
| `hangar bench [--runs N] [--network none\|bridge]` | Measure container start on your machine |
| `hangar ui` | Open the window |

`--json` prints one line of JSON for scripts, as the window gets it; `hangar registry` and `hangar share status` take it too.

---

## Benchmarks

All figures are medians, measured with the same `docker` CLI and the same
images for every engine, in one session on one machine.

### macOS

`alpine` running `true` and removed, 30 runs, Apple silicon Mac:

| Engine | Docker Engine API, p50 | p99 | `docker` CLI, p50 | p99 |
|--------|----------------------:|----:|------------------:|----:|
| **Hangar**       | **2.55 ms** | **4.72 ms** | **14.2 ms** | **17.4 ms** |
| Docker Desktop | 213 ms      | 774 ms      | 243 ms      | 351 ms      |
| OrbStack       | 380 ms      | 829 ms      | 442 ms      | 2383 ms     |

Most of Hangar's 14 ms through the `docker` CLI is the CLI itself starting up.

What the engine costs you while it runs:

| Metric | Hangar |
|--------|-----:|
| VM cold boot to ready | 112 ms |
| Guest kernel boot to PID 1 | 8 ms |
| Clean VM shutdown | 2.2 ms |
| Wake from sleep | about 150 ms |
| Daemon memory while the VM sleeps | about 15 MB |
| Memory per container for a shim | 0 MB (there is no shim) |
| Daemon CPU when idle | 0.0 % |
| Host to guest round trip, p50 / p99 | 31 µs / 62 µs |
| Guest kernel image | 10 MB |
| Guest agent (PID 1 and the container runtime) | under 1 MB |

### Linux

Six engines on one 16-core x86-64 Ubuntu 24.04 machine:

| Engine | `run --rm alpine true` | 200 MB container → host | 1 GB bind-mount write | 1 GB bind-mount read | `build`, 3 layers, no cache | Published port |
|--------|----:|----:|----:|----:|----:|----:|
| **Hangar**       | **188 ms** | **209 MB/s** | **1467 MB/s** | **3851 MB/s** | **1113 ms** | 10.3 Gbit/s |
| Docker Engine  | 697 ms  | 56 MB/s  | 819 MB/s | 1307 MB/s | 1723 ms | **100.7 Gbit/s** |
| Podman         | 1105 ms | 70 MB/s  | 593 MB/s | 907 MB/s  | 1148 ms | 51.9 Gbit/s |
| nerdctl        | 631 ms  | 72 MB/s  | 845 MB/s | 1485 MB/s | 1211 ms | 52.4 Gbit/s |
| Colima         | 635 ms  | 20 MB/s  | 493 MB/s | 1496 MB/s | 2472 ms | 0.8 Gbit/s |
| Docker Desktop | 714 ms  | 114 MB/s | 826 MB/s | 1283 MB/s | 2008 ms | 87.8 Gbit/s |

Hangar starts a container 3.4 times faster than Docker Engine and reads a
bind mount 2.9 times faster. It is slower on bulk traffic through a published
port, which Hangar relays in user space: fine for a web app, visible for large
transfers. The full write-up is in
[`bench/ubuntu-2026-10-26.md`](bench/ubuntu-2026-10-26.md).

### Windows

Windows 11 on a 16-core x86-64 PC, both engines on WSL 2:

| | Hangar | Docker Desktop |
|---|----:|----:|
| `docker run --rm alpine true` | **78 ms** | 491 ms |
| `docker exec … true` | **57 ms** | 89 ms |
| 200 MB container → host | **255 MB/s** | 40 MB/s |

The full write-up is in [`bench/windows-2026-10-25.md`](bench/windows-2026-10-25.md).

### Run them yourself

```bash
hangar bench --network bridge --runs 30     # container start, on your machine
bench/suite.sh                            # the full Linux comparison
```

Method and every other figure are in [`bench/results.json`](bench/results.json).

---

## Comparison

| | Hangar | Docker Desktop | OrbStack | Colima |
|---|:---:|:---:|:---:|:---:|
| Open source | ✅ Apache-2.0 | ❌ | ❌ | ✅ MIT |
| Free for work use | ✅ | Paid for larger companies | Paid | ✅ |
| macOS | ✅ | ✅ | ✅ | ✅ |
| Windows | ✅ | ✅ | ❌ | ❌ |
| Linux | ✅ | ✅ | ❌ | ✅ |
| Works with the `docker` CLI, Compose and buildx | ✅ | ✅ | ✅ | ✅ |
| A window for containers, images, volumes and networks | ✅ | ✅ | ✅ | ❌ |
| Kubernetes | ✅ | ✅ | ✅ | ✅ |
| Linux machines | ✅ | ❌ | ✅ | ❌ |
| Local domains with HTTPS | ✅ | ❌ | ✅ | ❌ |
| VM sleeps when idle | ✅ | ✅ | ❌ | ❌ |
| Import from the others | ✅ | ❌ | ✅ | ❌ |
| Container start on macOS (Docker API, p50) | **2.55 ms** | 213 ms | 380 ms | not measured |

---

## How Hangar Works

```
docker CLI ─┐
compose ────┼─ Docker Engine API ─► hangar daemon ── vsock ──► guest agent (PID 1)
buildx ─────┤                         owns the VM           clone3 → container
hangar UI ────┘
```

The VM uses a custom 10 MB kernel, and its PID 1 is a ~900 KB Rust agent.
That agent starts containers with a single `clone3` into namespaces and a
cgroup. There's no runc, no shim and no dockerd. More detail is in
[docs/development.md](docs/development.md#architecture).

---

## Documentation

- [docs.runkiri.com](https://docs.runkiri.com): guides for every feature
- [Features](docs/features.md): everything supported today, release files and known issues
- [Development](docs/development.md): building, running from source, architecture and repository layout
- [Release notes](docs/releases)

---

## Roadmap

Next are more ways to share (Tailscale and Cloudflare Tunnel, in 0.3.0) and
Coolify support (0.4.0). See [ROADMAP.md](ROADMAP.md) for what's in each
release.

---

## Community

Hangar is built in the open. Issues and pull requests are welcome: see
**[CONTRIBUTING.md](CONTRIBUTING.md)** and the [Code of Conduct](CODE_OF_CONDUCT.md).
Looking for a first contribution? Browse the
[`good first issue`](https://github.com/jamie-codez/hangar/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22) tickets.

<p>
  <a href="https://discord.gg/K5A8wuqcC">
    <img src="https://img.shields.io/badge/Join%20our%20Discord-5865F2?style=for-the-badge&logo=discord&logoColor=white" alt="Join our Discord" />
  </a>
</p>

<p align="center">
  <a href="https://www.star-history.com/#jamie-codez/hangar&Date">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=jamie-codez/hangar&type=Date&theme=dark">
      <img alt="Star History Chart" src="https://api.star-history.com/svg?repos=jamie-codez/hangar&type=Date">
    </picture>
  </a>
</p>

Thanks goes to these amazing people:

<a href="https://github.com/jamie-codez/hangar/graphs/contributors">
  <img src="https://contrib.rocks/image?repo=jamie-codez/hangar&max=200" alt="Contributors" />
</a>

---

## Security

Hangar updates itself, and checks each new release's signature first. To report
a vulnerability privately, see **[SECURITY.md](SECURITY.md)**.

---

## License

[Apache-2.0](LICENSE). Third-party licences are in [NOTICE](NOTICE). The guest
kernel is Linux (GPL-2.0); its config, patches and the source offer are in
[`guest/kernel`](guest/kernel).

The name "Hangar" and the Hangar logo are not covered by the licence. Forks are
welcome, under a different name and logo.
