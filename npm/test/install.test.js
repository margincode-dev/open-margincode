import { test } from "node:test";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import http from "node:http";
import os from "node:os";
import path from "node:path";

import {
  archiveName,
  defaultInstallDir,
  main,
  releaseTag,
  targetFor,
} from "../lib/install.js";

const ownTarget = targetFor(process.platform, process.arch);

test("targets are the four release.yml builds", () => {
  assert.deepEqual(targetFor("linux", "x64"), { triple: "x86_64-unknown-linux-gnu", windows: false });
  assert.deepEqual(targetFor("linux", "arm64"), { triple: "aarch64-unknown-linux-gnu", windows: false });
  assert.deepEqual(targetFor("darwin", "arm64"), { triple: "aarch64-apple-darwin", windows: false });
  assert.deepEqual(targetFor("win32", "x64"), { triple: "x86_64-pc-windows-msvc", windows: true });
  assert.equal(targetFor("darwin", "x64"), null);
  assert.equal(targetFor("freebsd", "x64"), null);
  assert.equal(targetFor("win32", "arm64"), null);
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

// A fake release: a tar.gz holding shell scripts named like the binaries. The fake `av` appends
// its arguments to $AV_LOG.
function fakeRelease(root, { omit = [], badSum = false } = {}) {
  const tag = "release/0.0.8";
  const name = archiveName(tag, ownTarget);
  const stem = name.replace(/\.tar\.gz$/, "");
  const build = path.join(root, "build");
  fs.mkdirSync(path.join(build, stem), { recursive: true });
  for (const bin of ["margincode", "av", "margincode-daemon"]) {
    if (omit.includes(bin)) continue;
    const body = bin === "av" ? '#!/bin/sh\necho "$@" >> "$AV_LOG"\n' : "#!/bin/sh\nexit 0\n";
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

async function setup(t, release = {}) {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "mc-npm-test-"));
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  const { tag, served } = fakeRelease(root, release);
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
  assert.ok(s.stderr.every((l) => l.startsWith("margincode install: ")));
  assert.ok(s.stderr.some((l) => l.includes("is not on PATH")));
  assert.ok(s.stderr.at(-1).includes("https://github.com/margincode-dev/open-margincode"));
  assert.deepEqual(s.server.requests, [
    `/release/0.0.8/${archiveName("release/0.0.8", ownTarget)}`,
    `/release/0.0.8/${archiveName("release/0.0.8", ownTarget)}.sha256`,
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

test("an unsupported platform fails with the build-from-source line", async (t) => {
  const s = await setup(t);
  const ctx = { ...s.ctx(s.repo), platform: "darwin", arch: "x64" };
  assert.equal(await main(["install"], ctx), 1);
  assert.ok(s.stderr.some((l) => l.includes("cargo build --release -p margincode-cli")));
  assert.deepEqual(s.server.requests, []);
});

test("anything but install prints the usage", async (t) => {
  const s = await setup(t);
  assert.equal(await main(["--help"], s.ctx(s.repo)), 0);
  assert.ok(s.stderr.join("\n").includes("npx margincode install"));
  assert.equal(await main(["frobnicate"], s.ctx(s.repo)), 1);
  assert.deepEqual(s.server.requests, []);
});
