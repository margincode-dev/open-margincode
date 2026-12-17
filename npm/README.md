# margincode (npm)

Installs [Margincode](https://github.com/margincode-dev/open-margincode), context-first version
control for coding agents (CLI `av`), and connects your agent, in one line:

```bash
cd your-repo && npx margincode@latest install                 # connects Claude Code
npx margincode@latest install --for cursor --for codex        # other agents
```

It downloads `margincode`, `av` and `margincode-daemon` from the GitHub release that matches this
package's version (`release/<version>`), checks the archive's SHA-256 before unpacking it, copies
the three binaries into `~/.local/bin`, then runs `av init` when the current directory is in a git
repository. These are the same binaries `scripts/install.sh` installs. The package has no
dependencies and no install script; it makes no network call but the two downloads, and it sends
no telemetry.

Targets: Linux x86_64 and arm64 (glibc 2.39 or newer), macOS on Apple silicon, and Windows x86_64
(the CLI only: `margincode.exe` and `av.exe` into `%LOCALAPPDATA%\margincode\bin`; the daemon runs
elsewhere, such as Docker or WSL). Anything else: build from source with
`cargo build --release -p margincode-cli -p margincode-daemon`.

Options: `--for AGENT` (repeatable, passed to `av init`), `--dir PATH` (or `MARGINCODE_INSTALL_DIR`),
`--version TAG` (or `MARGINCODE_VERSION`, e.g. `release/0.0.11`), `--no-init`. It needs Node 18.17
or newer and `tar`; on Windows it uses Windows' own `tar.exe` (Windows 10 and later), so Git Bash
works too. Keep `@latest`: without it, npx may run an installed `margincode` instead of this
package.

More: [docs/install.md](https://github.com/margincode-dev/open-margincode/blob/main/docs/install.md). MIT.
