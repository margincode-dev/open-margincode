# Install

The one-line installer in the [README](../README.md) is the shortest route. These are the other
channels, all built from the same release assets
(`margincode-v<version>-<target>.tar.gz`, with `margincode`, `av` and `margincode-daemon`).

The one-line install works on Ubuntu 22.04, Debian 12, Amazon Linux 2023 and newer. The binaries
themselves need only glibc 2.28 (Debian 11, RHEL 8), but the daemon's own Postgres needs glibc 2.34
and GCC 12's `libstdc++`: on Debian 11 or RHEL 8 and 9, use [Docker](#docker) or give the daemon
another server with `AV_DATABASE_URL`. Releases up to 0.0.12 need glibc 2.39 (Ubuntu 24.04): elsewhere
they install and then stop with ``version `GLIBC_2.39' not found``. Where the binaries do not run at
all (Alpine, say), use Docker or build from source
(`cargo build --release -p margincode-cli -p margincode-daemon`).

It installs into `~/.local/bin`, as `npx margincode@latest install` does. When that is not on `PATH`, it adds a line to the start-up file of
zsh or bash, so that a new terminal, and an agent started from it, finds `av`;
`MARGINCODE_NO_MODIFY_PATH=1` leaves the file alone.

macOS has builds for Apple silicon and, from 0.0.13, Intel
(`x86_64-apple-darwin`); every route below picks the right one. The binaries are not signed or
notarized: `curl`, npm, Homebrew and cargo-binstall do not mark a download as quarantined, so
Gatekeeper lets them run. An archive downloaded with a browser is quarantined; run
`xattr -d com.apple.quarantine margincode av margincode-daemon` after unpacking it.

## Windows

**Use [WSL](https://learn.microsoft.com/windows/wsl/install)** (Linux inside Windows), with your agent there too. In a
WSL terminal:

```bash
curl -fsSL https://open.margincode.dev/install.sh | sh
```

Then `av init` in your repository. Releases up to 0.0.12 need Ubuntu 24.04 or newer there.

### The native program

Windows also gets the CLI (`margincode.exe` and `av.exe`); `margincode-daemon` has no Windows build. The
programs are not signed. At least one antivirus removed those of 0.0.20; we found nothing wrong in them. From 0.0.21
on they are built another way, and that antivirus left those of 0.0.21 alone in a short test on one PC (January 2027). If
yours still stops them, leave the protection on and use WSL (not tried with that antivirus). In PowerShell (5.1 or 7):

```powershell
irm https://open.margincode.dev/install.ps1 | iex
```

`scripts/install.ps1` downloads the newest release's zip and its `.sha256` from GitHub Releases,
checks the SHA-256 (nothing is installed on a mismatch), copies the two programs into
`%LOCALAPPDATA%\margincode\bin` and puts that folder first in your user `PATH`, so that an older `av`
elsewhere does not run instead (it names one that it finds). `MARGINCODE_VERSION`
picks a release tag, `MARGINCODE_INSTALL_DIR` another folder, and `MARGINCODE_NO_MODIFY_PATH=1`
leaves `PATH` alone. Windows on Arm installs the x64 build, which runs emulated.

With Scoop, from this repository's `bucket/margincode.json` (updated for each release like the
Homebrew formula):

```powershell
scoop bucket add margincode https://github.com/margincode-dev/open-margincode
scoop install margincode/margincode
```

`npx margincode@latest install` works on Windows too, and installs the same two programs.

Then point `av` at a daemon. One of:

- **Margincode Cloud:** `av login https://ADDRESS`, with the address in your invitation, then
  `av send` in your repository.
- **Docker Desktop:** the [Docker](#docker) command below, then `av send` and `av init` in your repository; see
  "Native av.exe on Windows" in the [reference](reference.md) for the mounts a Windows checkout
  needs.
- **WSL:** it has a copy of `av` of its own, which this does not touch. Run everything there instead, as above.

## npm (`npx margincode@latest install`)

```bash
cd your-repo && npx margincode@latest install            # Claude Code, or the agents you have without it
npx margincode@latest install --for cursor --for codex   # other agents (passed to av init)
```

The npm package `margincode` (`npm/` in this repository, published by the release workflow) does
what the install script does, without piping a script into `sh`. It needs Node 18.17 or newer and
`tar`, and has no dependencies and no install script. On Windows it runs Windows' own
`%SystemRoot%\System32\tar.exe` (Windows 10 and later), so it works from Git Bash too, whose GNU
`tar` cannot read a zip or a `C:\` path.

Keep `@latest`: npx runs an executable named `margincode` that it finds first (in a
`node_modules/.bin`, or npm's global bin, such as `~/.local/bin` with `prefix=~/.local`), which
after an install can be Margincode's own CLI rather than this package.

- It downloads the release archive and its `.sha256` from this repository's GitHub releases, and
  nothing else: no GitHub API call, no telemetry. The release is `release/<package version>`, so a
  given package version installs that release's binaries (a maintainer can rebuild a release's files,
  which changes their checksums); `--version TAG` or
  `MARGINCODE_VERSION` picks another.
- It checks the archive's SHA-256 before unpacking it; on a mismatch nothing is installed.
- It copies `margincode`, `av` and `margincode-daemon` (the same binaries the script installs)
  into `~/.local/bin`, or `--dir PATH`, or `MARGINCODE_INSTALL_DIR`, and puts that directory on
  `PATH` for new terminals (your shell's start-up file; the user `PATH` on Windows), unless
  `MARGINCODE_NO_MODIFY_PATH=1` is set.
- Then, when the current directory is inside a git repository, it runs the installed `av init`
  there, with each `--for AGENT` given; `--no-init` skips that. Outside a repository it prints
  the next step.
- Windows gets the CLI only (`margincode.exe`, `av.exe` into
  `%LOCALAPPDATA%\margincode\bin`; Windows on Arm the x64 build, emulated) and no `av init`: the
  server runs in WSL or Docker, and the last lines on the screen say what to paste ([Windows](#windows)). Intel macOS gets its build from
  0.0.13. Other platforms get the build-from-source line.
- `MARGINCODE_RELEASE_BASE` replaces the download address; it exists for the package's own tests
  (`node --test` in `npm/`), not for installs.

The release workflow stages the package at the tag's version when the tag is `release/X.Y.Z`
(the release the package downloads), and skips with a notice otherwise. It stages with npm
trusted publishing (OIDC), with no token and with npm provenance: the package's settings on
npmjs.com name this repository and the workflow `release.yml` as its Trusted Publisher, which
allows staged publishing only. So the workflow runs `npm stage publish` (npm 11.15.0 or later,
Node 22.14 or later, both checked first) and the version is **not live** until a maintainer
approves it with 2FA, on the package's page on npmjs.com (the "Staged Packages" tab) or with
`npm stage approve <stage-id>` (`npm stage list margincode` lists the staged versions); the
workflow never approves. Without the Trusted Publisher setting the stage step fails; the GitHub
release stands either way. A version already staged cannot be staged again: the step then says
so and fails, and the staged one waits for approval. A release that is already published is not
rebuilt over: run the workflow by hand (`gh workflow run release.yml -f tag=release/X.Y.Z -f
npm_only=true`) to stage only the npm package for it, with no build and no upload; `-f
replace_assets=true` rebuilds and replaces its files on purpose (new SHA-256 sums, so the
Homebrew formula must be updated). Without either, a tag push or run for a published release
fails before uploading anything.

## Homebrew

macOS (Apple silicon; Intel from 0.0.13), and Linux (x86_64 and arm64):

```bash
brew tap margincode-dev/open-margincode https://github.com/margincode-dev/open-margincode
brew trust margincode-dev/open-margincode
brew install margincode
```

Homebrew asks for `brew trust` before it installs from any tap but its own. An older Homebrew that does not know the
command needs none.

The tap is this repository: Homebrew reads `Formula/margincode.rb` from it. The formula pins the
version and the SHA-256 of each archive, so it is updated by hand for every release (the sums are
in the release's `.sha256` files). `bucket/margincode.json`, the Scoop manifest, is updated the
same way.

## cargo-binstall

```bash
cargo binstall --git https://github.com/margincode-dev/open-margincode margincode-cli      # margincode and av
cargo binstall --git https://github.com/margincode-dev/open-margincode margincode-daemon   # the daemon
```

This downloads the release archive instead of compiling. The `--git` form is needed because the
crates are not published to crates.io. The metadata is in each crate's `Cargo.toml`
(`[package.metadata.binstall]`) and expects the release tag `release/<version>` matching the crate
version.

## Docker

```bash
docker run -d --name margincode -p 127.0.0.1:7420:7420 -e AV_LISTEN_OPEN=1 -v margincode:/data ghcr.io/margincode-dev/open-margincode
```

`AV_LISTEN_OPEN=1` tells the daemon that the port is published on this host's `127.0.0.1` only;
without it (or `-e AV_TOKEN=...`, which the CLI then needs too) a daemon on an open address refuses
to start. Publish the port wider only with a token.

The image holds `margincode-daemon`, `margincode` and `av`. With no `AV_DATABASE_URL` the daemon runs
its own Postgres under `/data/pg` (lite mode); keep `/data` on a volume. The dashboard is at
`http://localhost:7420/ui`. To use Compose with a separate Postgres and Qdrant, see
`deploy/docker-compose.yml`.

Then run `av send` in your repository, and `av init`: the daemon in the container cannot read your folders, so
the project is sent to it (its default branch, with the history). Later commits follow when an agent session
starts. From 0.0.20 on `av init` alone will do: it asks whether to send the project.

Tags: the release version (e.g. `0.0.21`) and `latest`.

## Update

Install the new version the way you installed the old one, then run `av up`: a daemon that `av up`
or `av init` started goes on running the old version until then, and `av up` replaces it. For the
Docker image, pull the new one and make the container again; the data is in the volume.

## Uninstall

1. `av uninstall` takes out what `av init` (and `integrations/claude-code/install.sh`) added to
   each agent's config, entry by entry: av's hooks, the MCP server named `av`, the OpenCode
   plugin `plugins/av.js`. Everything else in those files stays; a file left with nothing in it
   is deleted (Antigravity's config, which ships empty, is left empty). `--dry-run` shows what it
   would change, `--for AGENT` (repeatable) limits it to the named agents, and `--path FILE` adds
   a `--for mcp-json` file. It needs no daemon, and it deletes no data.
2. `av down` stops a daemon `av up` (or `av init`) started. For the Docker image:
   `docker rm -f margincode`; for Compose: `docker compose -f deploy/docker-compose.yml down`.
3. Remove the binaries the way they were installed:
   - the install script or `npx margincode@latest install`: delete `margincode`, `av` and
     `margincode-daemon` from `~/.local/bin` (or `MARGINCODE_INSTALL_DIR`, or the `--dir` given),
     and, if you did not run `av uninstall`, the line under `# margincode` that the installer put
     in your shell's start-up file;
   - Windows, `install.ps1` or npm: delete `%LOCALAPPDATA%\margincode\bin` (or
     `MARGINCODE_INSTALL_DIR`) and take it out of your user `PATH`;
   - Scoop: `scoop uninstall margincode`, then `scoop bucket rm margincode`;
   - Homebrew: `brew uninstall margincode`, then `brew untap margincode-dev/open-margincode`;
   - cargo-binstall: `cargo uninstall margincode-cli margincode-daemon`;
   - the Claude Code plugin (its hooks go with it): `claude plugin uninstall
     margincode@margincode`, then `claude plugin marketplace remove margincode`.
4. Optional, and it cannot be undone: delete the data. That is the records and repositories in
   `~/.margincode` (`AV_HOME`; an older install may use `~/.scholion`), the task workspaces in
   `~/ws` (`AV_WS_ROOT`), the database in `/var/lib/margincode` if you ran `av` as root, and, for Docker, the volume `margincode` (`docker volume rm margincode`)
   or the Compose volumes (`docker compose -f deploy/docker-compose.yml down -v`). `av init` also
   left `*.bak` copies beside each config it changed; `av uninstall` names them and keeps them.
   The ones beside the Antigravity and OpenCode configs can hold the av token itself, so delete
   or keep them on purpose.
