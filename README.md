# Dockyard

A fast, minimal Linux desktop client for an **existing** Docker Engine. Built with Tauri 2 (Rust) and Svelte 5, it targets Omarchy/Hyprland on ARM64 first, with x86_64 support.

Dockyard is a client only. It does not ship a daemon, VM, Kubernetes or cloud features.

[![ci](https://github.com/bhali16/dockyard/actions/workflows/ci.yml/badge.svg)](https://github.com/bhali16/dockyard/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

> Dockyard is an independent project and is not affiliated with or endorsed by Docker, Inc.

## Features
- **Containers:** list all/running/stopped with state, health, ports and uptime; start, stop, restart, pause, unpause and remove (never forced); run an image with env, ports, mounts and a command; open published HTTP ports; copy ID; inspect, with env values redacted by default.
- **Logs:** live follow, tail, timestamps, stdout/stderr tinting, pause, search, copy and download. The buffer is capped at 10,000 lines / ~5 MiB.
- **Terminal:** interactive `docker exec` with TTY via xterm.js. It prefers `bash` and falls back to `/bin/sh`, supports resize, and shows the exit code. Closing the tab detaches without killing the container.
- **Stats:** on-demand CPU, memory, network and block I/O for the selected container only.
- **Images:** pull with per-layer progress, tag, inspect, remove, run, and a dangling filter.
- **Volumes:** list (size and users), create, inspect, remove unused. Removal requires typing the volume name.
- **Networks:** list, inspect, create bridge, remove unused, connect/disconnect containers.
- **Compose:** projects grouped from container labels; start/stop/restart/up/down via `docker compose`; open the project folder.
- **Builds:** `docker buildx build` (falls back to `docker build`) from a chosen context, with streamed output and cancel. History only covers builds started in this session.
- **Cleanup:** preview by category with nothing selected by default, then an explicit confirmation. Execution uses the daemon's prune APIs and reports the space the daemon actually reclaimed, with errors per category. Named volumes and unused-but-tagged images are never pruned.
- **Live updates:** daemon events are coalesced every 250 ms, with automatic reconnect and backoff.

## Quick install (Arch / Omarchy)
```bash
git clone https://github.com/bhali16/dockyard.git
cd dockyard/packaging/arch
makepkg -si      # add -d if Rust/Node come from rustup/mise rather than pacman
```
This installs `/usr/bin/dockyard`, a desktop entry and an icon, so Dockyard appears in the app launcher. No prebuilt binaries are published yet.

## Requirements (Arch / Omarchy)
```bash
sudo pacman -S --needed webkit2gtk-4.1 base-devel openssl libayatana-appindicator librsvg pkgconf rust nodejs npm docker docker-compose docker-buildx
```
Your user must be able to open the Docker socket:
```bash
sudo usermod -aG docker "$USER"   # then log out and back in
```
Membership in the `docker` group is root-equivalent on rootful Docker. Never `chmod 666` the socket and never run Dockyard as root. Rootless Docker (`$XDG_RUNTIME_DIR/docker.sock`) is also supported.

## Develop / build
```bash
npm ci
npm run tauri dev                 # dev window with hot reload
npm run check && npm run build    # frontend type check + bundle
(cd src-tauri && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test)
npx tauri build --no-bundle       # release binary: src-tauri/target/release/dockyard
```

## Docker endpoint resolution
1. Socket path set in Settings.
2. `DOCKER_HOST`, `unix://` only. `tcp://`, `ssh://` and other remote transports are rejected with an explanation.
3. The current `docker context`, so the app talks to the same daemon as the CLI.
4. `/var/run/docker.sock`, then `$XDG_RUNTIME_DIR/docker.sock`.

The active endpoint, its source and the daemon version are shown in the top bar and in Settings. Compose and build subprocesses get `DOCKER_HOST` set to the same endpoint, so the CLI and the app always target one daemon.

## Architecture
```
Svelte UI ── src/lib/api (typed invoke + Channels) ──► Rust commands (src-tauri/src/commands)
                                                     ├─► Bollard ──► Docker socket
                                                     └─► cli/ (argv-only docker compose / buildx, kill_on_drop)
Docker events ─► streams/events.rs (250 ms coalescing, reconnect backoff) ─► UI stores ─► targeted refetch
```
- **Contract:** `src-tauri/src/dto.rs` ⇄ `src/lib/types/index.ts`. Change both together. Errors are `AppError { code, message, details }`.
- **Streams** (logs, stats, exec, pull, build, compose, events) return an id. `stream_cancel(id)` cancels the token, and subprocesses are killed and reaped. Every stream ends with an `end` or `error` event.
- **Security:**
  - Strict CSP and no remote content.
  - Capabilities limited to `core:default`, `dialog:allow-open` and `window-state:default`.
  - Every input is validated in Rust.
  - Paths and URLs to open are resolved server-side from daemon data, never taken from the UI.
  - Logs and labels are rendered as text, never HTML.
- **Persistence:** theme, sidebar width and selected view go to `settings.json` in the app config dir. Window size uses `tauri-plugin-window-state`.

## Troubleshooting
| Symptom | Fix |
|---|---|
| "Permission denied" | Add your user to the `docker` group and re-login (see above). |
| "Cannot reach the Docker daemon" | `systemctl start docker.socket`, or set the socket path in Settings. |
| Remote `DOCKER_HOST` rejected | Remote transports are not supported in the MVP. Use a local unix socket. |
| Compose/Build says CLI missing | Install `docker-compose` / `docker-buildx`. |
| Terminal: "no shell" | The image has no `/bin/sh` (distroless/scratch). Use Logs/Inspect instead. |

## Known limitations
- No remote (tcp/ssh) endpoints, Files tab, Kubernetes or VM management.
- Image platform comes from per-image inspect (8 at a time). It is slow only with very large image counts.
- Shell-less image detection relies on exec error text or exit code 126/127.
- No virtualization of large tables. Log DOM is capped instead.
- The container status text ("Up 3 minutes") refreshes on daemon events or a manual Refresh, not on a timer.
- No frontend unit tests yet. Rust has 51 unit tests plus 2 ignored live smoke tests (`cargo test -- --ignored`, needs Docker access).

## Measured performance (release build, aarch64, Omarchy/Hyprland, empty daemon)
| Metric | Target | Measured |
|---|---|---|
| Binary size | — | 6.3 MB |
| Idle memory (PSS: dockyard + WebKitWebProcess + WebKitNetworkProcess) | < 150 MB | ~217 MB (75 + 116 + 26) |
| CPU (lifetime avg incl. startup, 15 s) | < 1 % idle | ~1 % per process |

Most of the memory is WebKitGTK itself. These numbers are with no containers. Re-measure with real workloads.

## Contributing
Issues and pull requests are welcome. Before opening a PR, run the checks under "Develop / build". CI runs them on x86_64 and arm64.

## License
[MIT](LICENSE) © 2026 Waqar Ahmad Khan
