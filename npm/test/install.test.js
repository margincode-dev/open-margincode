import { test } from "node:test";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { execFileSync, spawnSync } from "node:child_process";
import fs from "node:fs";
import http from "node:http";
import os from "node:os";
import path from "node:path";

import {
  archiveName,
  defaultInstallDir,
  fromWsl,
  main,
  onPath,
  releaseTag,
  startFile,
  WINDOWS_PATH,
  tarCommand,
  targetFor,
} from "../lib/install.js";

const ownTarget = targetFor(process.platform, process.arch);
// The release job sets the package version to the tag's before it runs these tests.
const TAG = `release/${JSON.parse(fs.readFileSync(new URL("../package.json", import.meta.url), "utf8")).version}`;

test("targets are the five release.yml builds", () => {
  assert.deepEqual(targetFor("linux", "x64"), { triple: "x86_64-unknown-linux-gnu", windows: false });
  assert.deepEqual(targetFor("linux", "arm64"), { triple: "aarch64-unknown-linux-gnu", windows: false });
  assert.deepEqual(targetFor("darwin", "arm64"), { triple: "aarch64-apple-darwin", windows: false });
  assert.deepEqual(targetFor("win32", "x64"), { triple: "x86_64-pc-windows-msvc", windows: true });
  assert.deepEqual(targetFor("darwin", "x64"), { triple: "x86_64-apple-darwin", windows: false });
  assert.deepEqual(targetFor("win32", "arm64"), { triple: "x86_64-pc-windows-msvc", windows: true });
  assert.equal(targetFor("freebsd", "x64"), null);
  assert.equal(targetFor("linux", "ia32"), null);
});

test("the tag comes from --version, then MARGINCODE_VERSION, then the package version", () => {
  assert.equal(releaseTag("v0.1.0", { MARGINCODE_VERSION: "release/0.0.7" }, "0.0.8"), "v0.1.0");
  assert.equal(releaseTag(undefined, { MARGINCODE_VERSION: "release/0.0.7" }, "0.0.8"), "release/0.0.7");
  assert.equal(releaseTag(undefined, {}, "0.0.8"), "release/0.0.8");
});

test("archive names follow release.yml", () => {
  const linux = targetFor("linux", "x64");
  const win = targetFor("win32", "x64");
  assert.equal(archiveName("release/0.0.8", linux), "margincode-v0.0.8-x86_64-unknown-linux-gnu.tar.gz");
  assert.equal(archiveName("v0.1.0", linux), "margincode-v0.1.0-x86_64-unknown-linux-gnu.tar.gz");
  assert.equal(archiveName("release/0.0.8", win), "margincode-v0.0.8-x86_64-pc-windows-msvc.zip");
});

test("the install dir is --dir, then MARGINCODE_INSTALL_DIR, then the platform default", () => {
  assert.equal(defaultInstallDir("linux", {}, "/home/u"), "/home/u/.local/bin");
  assert.equal(defaultInstallDir("linux", { MARGINCODE_INSTALL_DIR: "/opt/bin" }, "/home/u"), "/opt/bin");
  assert.equal(
    defaultInstallDir("win32", { LOCALAPPDATA: "C:\\Users\\u\\AppData\\Local" }, "C:\\Users\\u"),
    "C:\\Users\\u\\AppData\\Local\\margincode\\bin",
  );
});

test("Windows uses its own tar.exe, which reads C:\\ paths and zips; GNU tar from Git Bash does not", () => {
  const seen = [];
  const exists = (want) => (file) => {
    seen.push(file);
    return file === want;
  };
  const sys = "D:\\Win\\System32\\tar.exe";
  assert.equal(tarCommand("win32", { SystemRoot: "D:\\Win" }, exists(sys)), sys);
  assert.equal(tarCommand("win32", { windir: "D:\\Win" }, exists(sys)), sys);
  assert.equal(tarCommand("win32", {}, exists("C:\\Windows\\System32\\tar.exe")), "C:\\Windows\\System32\\tar.exe");
  assert.equal(tarCommand("win32", { SystemRoot: "D:\\Win" }, exists("nothing")), "tar");
  seen.length = 0;
  assert.equal(tarCommand("linux", { SystemRoot: "D:\\Win" }, exists(sys)), "tar");
  assert.equal(tarCommand("darwin", {}, exists(sys)), "tar");
  assert.deepEqual(seen, []);
});

test("PATH is matched case-insensitively on Windows, with or without a trailing separator", () => {
  const dir = "C:\\Users\\Alice\\AppData\\Local\\margincode\\bin";
  assert.ok(onPath(dir, { Path: "C:\\Windows;c:\\users\\alice\\appdata\\local\\margincode\\bin\\" }, "win32"));
  assert.ok(onPath(dir, { PATH: `C:\\Windows;${dir}` }, "win32"));
  assert.ok(onPath(dir, { PATH: `"${dir}"` }, "win32"));
  assert.ok(!onPath(dir, { PATH: "C:\\Windows;C:\\Users\\Alice\\bin" }, "win32"));
  assert.ok(onPath("/home/u/.local/bin", { PATH: "/usr/bin:/home/u/.local/bin/" }, "linux"));
  assert.ok(!onPath("/home/u/.local/bin", { PATH: "/usr/bin:/HOME/u/.local/bin" }, "linux"));
});

// A fake release: a tar.gz holding shell scripts named like the binaries. The fake `av` appends
// its arguments to $AV_LOG.
function fakeRelease(root, { omit = [], badSum = false, broken = false } = {}) {
  const tag = TAG;
  const name = archiveName(tag, ownTarget);
  const stem = name.replace(/\.tar\.gz$/, "");
  const build = path.join(root, "build");
  fs.mkdirSync(path.join(build, stem), { recursive: true });
  for (const bin of ["margincode", "av", "margincode-daemon"]) {
    if (omit.includes(bin)) continue;
    let body = bin === "av" ? '#!/bin/sh\necho "$@" >> "$AV_LOG"\n' : "#!/bin/sh\nexit 0\n";
    if (broken) body = `#!/bin/sh\necho "${bin}: version 'GLIBC_2.99' not found" >&2\nexit 1\n`;
    fs.writeFileSync(path.join(build, stem, bin), body, { mode: 0o644 });
  }
  fs.writeFileSync(path.join(build, stem, "README.md"), "readme\n");
  const served = path.join(root, "served");
  fs.mkdirSync(served);
  const archive = path.join(served, name);
  execFileSync("tar", ["-czf", archive, "-C", build, stem]);
  const sum = badSum ? "0".repeat(64) : createHash("sha256").update(fs.readFileSync(archive)).digest("hex");
  fs.writeFileSync(`${archive}.sha256`, `${sum}  ${name}\n`);
  return { tag, served };
}

async function serve(dir, tag) {
  const requests = [];
  const server = http.createServer((req, res) => {
    requests.push(req.url);
    const prefix = `/${tag}/`;
    const file = req.url.startsWith(prefix) ? path.join(dir, req.url.slice(prefix.length)) : null;
    if (file && fs.existsSync(file)) {
      res.writeHead(200);
      res.end(fs.readFileSync(file));
    } else {
      res.writeHead(404);
      res.end();
    }
  });
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  return { base: `http://127.0.0.1:${server.address().port}`, requests, close: () => server.close() };
}

// release: options for fakeRelease, or null to serve nothing (for tests that download nothing,
// so they run on any host).
async function setup(t, release = {}) {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "mc-npm-test-"));
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  let tag = TAG;
  let served = path.join(root, "served");
  if (release) ({ tag, served } = fakeRelease(root, release));
  else fs.mkdirSync(served);
  const server = await serve(served, tag);
  t.after(server.close);
  const home = path.join(root, "home");
  const tmp = path.join(root, "tmp");
  const repo = path.join(root, "repo");
  const outside = path.join(root, "outside");
  for (const d of [home, tmp, path.join(repo, ".git"), path.join(repo, "sub"), outside]) {
    fs.mkdirSync(d, { recursive: true });
  }
  const log = path.join(root, "av.log");
  const stderr = [];
  const ctx = (cwd) => ({
    platform: process.platform,
    arch: process.arch,
    home,
    cwd,
    tmpdir: tmp,
    env: { PATH: process.env.PATH, HOME: home, AV_LOG: log, MARGINCODE_RELEASE_BASE: server.base },
    log: (line) => stderr.push(line),
  });
  const bin = path.join(home, ".local", "bin");
  return { root, home, tmp, repo, outside, log, stderr, ctx, bin, server };
}

const avRuns = (log) => (fs.existsSync(log) ? fs.readFileSync(log, "utf8") : "");

test("installs the three binaries, runs av init in a git repository and cleans up", async (t) => {
  if (!ownTarget || ownTarget.windows) return t.skip("no fake release for this platform");
  const s = await setup(t);
  const code = await main(["install", "--for", "cursor"], s.ctx(path.join(s.repo, "sub")));
  assert.equal(code, 0, s.stderr.join("\n"));
  assert.deepEqual(fs.readdirSync(s.bin).sort(), ["av", "margincode", "margincode-daemon"]);
  for (const bin of fs.readdirSync(s.bin)) {
    assert.equal(fs.statSync(path.join(s.bin, bin)).mode & 0o777, 0o755);
  }
  assert.equal(avRuns(s.log), "init --for cursor\n");
  assert.deepEqual(fs.readdirSync(s.tmp), []);
  assert.ok(s.stderr.slice(0, -1).every((l) => l.startsWith("margincode install: ")));
  assert.ok(s.stderr.some((l) => l.includes("is not on PATH")));
  assert.match(s.stderr.at(-4), /stuck.*github\.com\/margincode-dev\/open-margincode\/discussions$/);
  assert.match(s.stderr.at(-3), /a star helps.*github\.com\/margincode-dev\/open-margincode$/);
  assert.equal(s.stderr.at(-1), `\n    export PATH="${s.bin}:$PATH"\n`);
  assert.deepEqual(s.server.requests, [
    `/${TAG}/${archiveName(TAG, ownTarget)}`,
    `/${TAG}/${archiveName(TAG, ownTarget)}.sha256`,
  ]);
});

test("outside a git repository it installs and prints the next step instead of av init", async (t) => {
  if (!ownTarget || ownTarget.windows) return t.skip("no fake release for this platform");
  const s = await setup(t);
  assert.equal(await main(["install"], s.ctx(s.outside)), 0, s.stderr.join("\n"));
  assert.ok(fs.existsSync(path.join(s.bin, "av")));
  assert.equal(avRuns(s.log), "");
  assert.ok(s.stderr.some((l) => l.includes("av init")));
});

test("--no-init installs without running av init", async (t) => {
  if (!ownTarget || ownTarget.windows) return t.skip("no fake release for this platform");
  const s = await setup(t);
  const dir = path.join(s.root, "custom");
  assert.equal(await main(["install", "--no-init", "--dir", dir], s.ctx(s.repo)), 0, s.stderr.join("\n"));
  assert.ok(fs.existsSync(path.join(dir, "margincode-daemon")));
  assert.ok(!fs.existsSync(s.bin));
  assert.equal(avRuns(s.log), "");
});

test("start installs, then hands every other argument to av start in this directory", async (t) => {
  if (!ownTarget || ownTarget.windows) return t.skip("no fake release for this platform");
  const s = await setup(t);
  const line = ["start", "https://board.example", "BCDF-GHJK", "--for", "codex", "--notes-only"];
  assert.equal(await main(line, s.ctx(s.repo)), 0, s.stderr.join("\n"));
  assert.equal(avRuns(s.log), "start https://board.example BCDF-GHJK --for codex --notes-only\n");
  assert.ok(fs.existsSync(path.join(s.bin, "margincode-daemon")));
});

test("npm and install.sh put the same line in the same start-up file, once between them", async (t) => {
  if (!ownTarget || ownTarget.windows) return t.skip("no fake release for this platform");
  for (const shell of ["zsh", "bash"]) {
    const s = await setup(t);
    const SHELL = `/bin/${shell}`;
    const ctx = s.ctx(s.repo);
    ctx.env.SHELL = SHELL;
    assert.equal(await main(["install", "--no-init"], ctx), 0, s.stderr.join("\n"));
    const rc = startFile(process.platform, ctx.env, s.home);
    assert.ok(s.stderr.some((l) => l.includes(`added ${s.bin} to PATH in ${rc}`)), s.stderr.join("\n"));
    const after = fs.readFileSync(rc, "utf8");
    assert.equal(after, `\n# margincode\nexport PATH="${s.bin}:$PATH"\n`);
    assert.ok(installSh(s, [], { SHELL }).stderr.includes(`${rc} already puts ${s.bin} on PATH`));
    assert.equal(fs.readFileSync(rc, "utf8"), after);
    fs.rmSync(rc);
    ctx.env.MARGINCODE_NO_MODIFY_PATH = "1";
    assert.equal(await main(["install", "--no-init"], ctx), 0);
    assert.ok(!fs.existsSync(rc));
  }
});

test("Windows' npx started in WSL installs nothing and gives the line to paste there", async (t) => {
  const s = await setup(t, null);
  const env = { INIT_CWD: "\\\\wsl.localhost\\Ubuntu\\home\\ann\\projects" };
  const ctx = { ...s.ctx("C:\\Windows"), platform: "win32", arch: "x64", env };
  assert.equal(await main(["install", "--no-init"], ctx), 1);
  assert.match(s.stderr.join("\n"), /nothing was installed[^]*\n    curl -fsSL https:\/\/open\.margincode\.dev\/install\.sh \| sh\n$/);
  s.stderr.length = 0;
  assert.equal(await main(["start", "https://board.example", "BCDF-GHJK", "--for", "codex"], ctx), 1);
  assert.ok(s.stderr.join("\n").includes("install.sh | sh -s -- start https://board.example BCDF-GHJK --for codex\n"));
  assert.deepEqual(s.server.requests, []);

  const wsl = (cwd, platform = "win32") => fromWsl(platform, {}, cwd);
  assert.ok(wsl("\\\\wsl$\\Ubuntu\\home\\ann"));
  assert.ok(wsl("\\\\?\\UNC\\wsl.localhost\\Ubuntu\\home"));
  assert.ok(!wsl("C:\\Users\\ann\\wsl.localhost\\x"));
  assert.ok(!wsl("\\\\server\\share"));
  assert.ok(!wsl("/home/ann", "linux"));
});

test("on Windows it puts av on PATH and says what is left, WSL first", async (t) => {
  const s = await setup(t, null);
  const win = targetFor("win32", "x64");
  const stem = archiveName(TAG, win).replace(/\.zip$/, "");
  const build = path.join(s.root, "build");
  fs.mkdirSync(path.join(build, stem), { recursive: true });
  for (const bin of ["margincode.exe", "av.exe"]) fs.writeFileSync(path.join(build, stem, bin), "x");
  const served = path.join(s.root, "served", `${stem}.zip`);
  // a tar under a zip's name: the tar of the computer that runs this test may read no zip
  execFileSync("tar", ["-czf", served, "-C", build, stem]);
  const sum = createHash("sha256").update(fs.readFileSync(served)).digest("hex");
  fs.writeFileSync(`${served}.sha256`, `${sum}  ${stem}.zip\n`);

  const dir = path.join(s.root, "bin");
  const added = [];
  const ctx = { ...s.ctx(s.repo), platform: "win32", arch: "x64" };
  ctx.addToWindowsPath = async (d) => added.push(d) > 0;
  assert.equal(await main(["install", "--dir", dir], ctx), 0, s.stderr.join("\n"));
  assert.deepEqual(added, [dir]);
  const said = s.stderr.join("\n");
  assert.match(said, /to your user PATH: a new terminal finds av/);
  assert.ok(said.indexOf("WSL") < said.indexOf("Docker Desktop"), said);
  assert.match(said, /    av init\n/);
  assert.ok(!said.includes("AV_URL"), said);

  assert.ok(!WINDOWS_PATH.includes('"'), "it is an argument of powershell");
  assert.ok(WINDOWS_PATH.includes("TrimEnd('\\')"), "one backslash");

  ctx.env.MARGINCODE_NO_MODIFY_PATH = "1";
  assert.equal(await main(["install", "--dir", dir], ctx), 0);
  assert.equal(added.length, 1);

  fs.rmSync(path.join(dir, "margincode.exe"));
  fs.mkdirSync(path.join(dir, "margincode.exe", "in the way"), { recursive: true });
  assert.equal(await main(["install", "--dir", dir], ctx), 1);
  assert.match(s.stderr.join("\n"), /did not let margincode\.exe be put in[^]*Leave the protection on and use WSL/);
});

test("start without an address and a code prints the usage and installs nothing", async (t) => {
  const s = await setup(t, null);
  for (const line of [["start"], ["start", "https://board.example"], ["start", "--help"]]) {
    assert.equal(await main(line, s.ctx(s.repo)), line.includes("--help") ? 0 : 1);
  }
  assert.ok(s.stderr.join("\n").includes("npx --yes margincode@latest start URL CODE"));
  assert.deepEqual(s.server.requests, []);
});

test("a checksum mismatch installs nothing", async (t) => {
  if (!ownTarget || ownTarget.windows) return t.skip("no fake release for this platform");
  const s = await setup(t, { badSum: true });
  assert.equal(await main(["install"], s.ctx(s.repo)), 1);
  assert.ok(!fs.existsSync(s.bin));
  assert.ok(s.stderr.some((l) => l.includes("checksum mismatch")));
  assert.deepEqual(fs.readdirSync(s.tmp), []);
});

test("an archive without one of the binaries installs nothing", async (t) => {
  if (!ownTarget || ownTarget.windows) return t.skip("no fake release for this platform");
  const s = await setup(t, { omit: ["margincode-daemon"] });
  assert.equal(await main(["install"], s.ctx(s.repo)), 1);
  assert.ok(!fs.existsSync(s.bin));
  assert.ok(s.stderr.some((l) => l.includes("margincode-daemon")));
  assert.deepEqual(fs.readdirSync(s.tmp), []);
});

test("binaries that do not run on this system replace nothing, and the error says why", async (t) => {
  if (!ownTarget || ownTarget.windows) return t.skip("no fake release for this platform");
  const s = await setup(t, { broken: true });
  fs.mkdirSync(s.bin, { recursive: true });
  fs.writeFileSync(path.join(s.bin, "margincode"), "the old one");
  assert.equal(await main(["install"], s.ctx(s.repo)), 1);
  assert.deepEqual(fs.readdirSync(s.bin), ["margincode"]);
  assert.equal(fs.readFileSync(path.join(s.bin, "margincode"), "utf8"), "the old one");
  assert.ok(s.stderr.some((l) => l.includes("GLIBC_2.99") && l.includes("docs/install.md")), s.stderr.join("\n"));
});

// scripts/install.sh with a `curl` that copies from the fake release.
function installSh(s, args = [], more = {}) {
  const fake = path.join(s.root, "fake-bin");
  fs.mkdirSync(fake, { recursive: true });
  const curl = `#!/bin/sh\nwhile [ $# -gt 0 ]; do [ "$1" = -o ] && out=$2; url=$1; shift; done\ncp "${s.root}/served/\${url##*/}" "$out"\n`;
  fs.writeFileSync(path.join(fake, "curl"), curl, { mode: 0o755 });
  const input = fs.readFileSync(new URL("../../scripts/install.sh", import.meta.url));
  const env = { PATH: `${fake}:${process.env.PATH}`, HOME: s.home, TMPDIR: s.tmp, MARGINCODE_VERSION: TAG, AV_LOG: s.log, ...more };
  return spawnSync("sh", ["-s", "--", ...args], { input, cwd: s.repo, env, encoding: "utf8" });
}

test("install.sh installs the three binaries", async (t) => {
  if (!ownTarget || ownTarget.windows) return t.skip("no fake release for this platform");
  const s = await setup(t);
  const { status, stderr } = installSh(s);
  assert.equal(status, 0, stderr);
  assert.deepEqual(fs.readdirSync(s.bin).sort(), ["av", "margincode", "margincode-daemon"]);
});

test("install.sh puts av on PATH in the shell's start-up file, once", async (t) => {
  if (!ownTarget || ownTarget.windows) return t.skip("no fake release for this platform");
  const s = await setup(t);
  const rc = path.join(s.home, ".zshrc"), line = `export PATH="${s.bin}:$PATH"`;
  fs.writeFileSync(rc, "alias ll='ls -l'");
  const first = installSh(s, [], { SHELL: "/bin/zsh" });
  assert.equal(first.status, 0, first.stderr);
  assert.ok(first.stderr.includes(`added ${s.bin} to PATH in ${rc}`), first.stderr);
  assert.ok(first.stderr.endsWith(`\n\n    ${line}\n\n`), first.stderr);
  const after = fs.readFileSync(rc, "utf8");
  assert.ok(after.startsWith("alias ll='ls -l'\n") && after.split("\n").includes(line), after);
  assert.ok(installSh(s, [], { SHELL: "/bin/zsh" }).stderr.includes(`${rc} already puts ${s.bin} on PATH`));
  assert.equal(fs.readFileSync(rc, "utf8"), after);
});

test("install.sh leaves the start-up files alone when told to, for a shell it does not know, or when av is on PATH", async (t) => {
  if (!ownTarget || ownTarget.windows) return t.skip("no fake release for this platform");
  const s = await setup(t);
  for (const more of [{ SHELL: "/bin/bash", MARGINCODE_NO_MODIFY_PATH: "1" }, { SHELL: "/usr/bin/fish" }, { SHELL: "" }]) {
    const { status, stderr } = installSh(s, [], more);
    assert.equal(status, 0, stderr);
    assert.match(stderr, /is not on PATH: add the line below/);
    assert.match(stderr, /\n {4}export PATH="[^"]*"\n\n$/);
  }
  const on = installSh(s, [], { SHELL: "/bin/bash", PATH: `${path.join(s.root, "fake-bin")}:${s.bin}:${process.env.PATH}` });
  assert.doesNotMatch(on.stderr, /PATH/);
  assert.deepEqual(fs.readdirSync(s.home).filter((f) => /rc$|profile$/.test(f)), []);
});

test("install.sh goes first when an older av is found before it", async (t) => {
  if (!ownTarget || ownTarget.windows) return t.skip("no fake release for this platform");
  const s = await setup(t), old = path.join(s.root, "old");
  fs.mkdirSync(old);
  fs.writeFileSync(path.join(old, "av"), "#!/bin/sh\n", { mode: 0o755 });
  const PATH = `${path.join(s.root, "fake-bin")}:${old}:${s.bin}:${process.env.PATH}`;
  const { stderr } = installSh(s, [], { SHELL: "/bin/bash", PATH });
  assert.ok(stderr.includes(`another av is in ${old}/av`), stderr);
  assert.ok(stderr.includes(`export PATH="${s.bin}:$PATH"`), stderr);
});

test("install.sh writes the whole path of a folder given as a relative one", async (t) => {
  if (!ownTarget || ownTarget.windows) return t.skip("no fake release for this platform");
  const s = await setup(t);
  const { status, stderr } = installSh(s, [], { SHELL: "/bin/zsh", MARGINCODE_INSTALL_DIR: "relbin" });
  assert.equal(status, 0, stderr);
  const line = `export PATH="${fs.realpathSync(s.repo)}/relbin:$PATH"`;
  assert.ok(fs.readFileSync(path.join(s.home, ".zshrc"), "utf8").includes(line));
});

test("install.sh start hands the board's line to av start, and says nothing of av init", async (t) => {
  if (!ownTarget || ownTarget.windows) return t.skip("no fake release for this platform");
  const s = await setup(t);
  const { status, stderr } = installSh(s, ["start", "https://board.example", "BCDF-GHJK", "--for", "codex"]);
  assert.equal(status, 0, stderr);
  assert.equal(avRuns(s.log), "start https://board.example BCDF-GHJK --for codex\n");
  assert.deepEqual(fs.readdirSync(s.tmp), []);
  assert.doesNotMatch(stderr, /av init/);
  assert.ok(stderr.includes(`\n    export PATH="${s.bin}:$PATH"\n`), stderr);
});

test("install.sh leaves nothing behind when the binaries do not run on this system", async (t) => {
  if (!ownTarget || ownTarget.windows) return t.skip("no fake release for this platform");
  const s = await setup(t, { broken: true });
  const { status, stderr } = installSh(s);
  assert.equal(status, 1, stderr);
  assert.deepEqual(fs.readdirSync(s.bin), []);
  assert.match(stderr, /GLIBC_2\.99[^]*docs\/install\.md/);
  assert.doesNotMatch(stderr, /installed margincode/);
});

test("an unsupported platform fails with the build-from-source line", async (t) => {
  const s = await setup(t, null);
  const ctx = { ...s.ctx(s.repo), platform: "freebsd", arch: "x64" };
  assert.equal(await main(["install"], ctx), 1);
  assert.ok(s.stderr.some((l) => l.includes("cargo build --release -p margincode-cli")));
  assert.deepEqual(s.server.requests, []);
});

test("anything but install prints the usage", async (t) => {
  const s = await setup(t, null);
  assert.equal(await main(["--help"], s.ctx(s.repo)), 0);
  assert.ok(s.stderr.join("\n").includes("npx margincode@latest install"));
  assert.equal(await main(["frobnicate"], s.ctx(s.repo)), 1);
  assert.deepEqual(s.server.requests, []);
});
