# Security

## Reporting a vulnerability

Please do not open a public issue for a vulnerability. Report it privately, by either route:

1. GitHub: "Report a vulnerability" under the repository's
   [Security tab](https://github.com/margincode-dev/open-margincode/security), when that button is
   shown.
2. Email hello@margincode.dev with "security" in the subject.

Include:

- the version (`av --version`);
- how to reproduce it;
- what an attacker gains.

Margincode has one maintainer. You get a reply within 3 working days. A fix ships in a release with
an entry in [CHANGELOG.md](CHANGELOG.md), and you are credited there if you want to be.

## Supported versions

Only the latest release. Releases are tagged `release/X.Y.Z`.

## What this project is and is not

Margincode has not had an outside security audit. Most of the code was written by AI coding agents
(see [How this was built](docs/reference.md#how-this-was-built)). Treat it as a tool for your own machine or a
network you trust. What it does and does not do:

- The daemon listens on `127.0.0.1:7420` by default. A non-loopback `AV_LISTEN` needs `AV_TOKEN`
  or `AV_LISTEN_OPEN=1`, or the daemon refuses to start.
- Auth is one optional shared token, `AV_TOKEN`, on every route but `/healthz` and `/ui`. Without
  it the daemon is open to anyone who can reach the port.
- The daemon never runs repository commands. Validations are reported by clients.
- A record, a task's title and goal, a backlog item, a target, or a dream verdict that looks like
  it holds a credential (an API key, a token, a private key block) is refused before it is stored,
  since every agent reads it and only `av remove` takes it out again. Only prefix-anchored shapes are matched, so this
  catches pasted keys, not every secret; constitution amendments, conventions and the post-merge
  check command are not checked (the list is in "Keys in records" in `docs/reference.md`);
  `AV_RECORD_SECRET_CHECK=off` turns it off.
- Margincode collects no telemetry.

## Past advisories

Release 0.0.5 shipped two security fixes (details in [CHANGELOG.md](CHANGELOG.md)):

- A daemon without `AV_TOKEN` now refuses requests a web page on another site could send through
  the browser (DNS rebinding).
- A backup remote's user and password no longer reach the daemon's log, the backup's stored error,
  the API or the MCP `status` tool.
