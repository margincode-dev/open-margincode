import { createHash } from "node:crypto";
import { execFile, spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { parseArgs } from "node:util";

const REPO = "margincode-dev/open-margincode";
const RELEASES = `https://github.com/${REPO}/releases/download`;
const BUILD_FROM_SOURCE = "cargo build --release -p margincode-cli -p margincode-daemon";
const OTHER_ROUTES = `Docker and building from source: https://github.com/${REPO}/blob/main/docs/install.md`;

export const USAGE = `usage: npx margincode@latest install [--for AGENT]... [--dir PATH] [--version TAG] [--no-init]
       npx --yes margincode@latest start URL CODE [--for AGENT] [--notes-only] [--yes]

install downloads margincode, av and margincode-daemon from the GitHub release of ${REPO},
checks their SHA-256, installs them, then runs \`av init\` when the current directory is in a
git repository (--for is passed to it; --no-init skips it).

start (the line a Margincode board gives you) installs them the same way, then runs
\`av start\` with the same arguments: it signs in, sends this project and starts your agent.

  --dir PATH      where the binaries go (else MARGINCODE_INSTALL_DIR, else ~/.local/bin;
                  on Windows %LOCALAPPDATA%\\margincode\\bin)
  --version TAG   a release tag such as release/0.0.13 (else MARGINCODE_VERSION, else the
                  release of this package's version)`;

class InstallError extends Error {}

// The targets .github/workflows/release.yml builds; Windows gets the CLI only.
export function targetFor(platform, arch) {
  const triples = {
    "linux-x64": "x86_64-unknown-linux-gnu",
    "linux-arm64": "aarch64-unknown-linux-gnu",
    "darwin-arm64": "aarch64-apple-darwin",
    "darwin-x64": "x86_64-apple-darwin",
    "win32-x64": "x86_64-pc-windows-msvc",
    // Windows on Arm runs the x64 build emulated.
    "win32-arm64": "x86_64-pc-windows-msvc",
  };
  const triple = triples[`${platform}-${arch}`];
  return triple ? { triple, windows: platform === "win32" } : null;
}

export function releaseTag(flag, env, packageVersion) {
  return flag || env.MARGINCODE_VERSION || `release/${packageVersion}`;
}

// As release.yml names archives: release/0.1.0 -> v0.1.0
export function archiveStem(tag, target) {
  const ver = tag.replace(/^release\//, "").replace(/^v/, "");
  return `margincode-v${ver}-${target.triple}`;
}

export function archiveName(tag, target) {
  return archiveStem(tag, target) + (target.windows ? ".zip" : ".tar.gz");
}

export function defaultInstallDir(platform, env, home) {
  if (env.MARGINCODE_INSTALL_DIR) return env.MARGINCODE_INSTALL_DIR;
  if (platform === "win32") {
    const local = env.LOCALAPPDATA || path.win32.join(home, "AppData", "Local");
    return path.win32.join(local, "margincode", "bin");
  }
  return path.posix.join(home, ".local", "bin");
}

function binaries(target) {
  return target.windows ? ["margincode.exe", "av.exe"] : ["margincode", "av", "margincode-daemon"];
}

function packageVersion() {
  const pkg = new URL("../package.json", import.meta.url);
  return JSON.parse(fs.readFileSync(pkg, "utf8")).version;
}

async function download(url) {
  let res;
  try {
    res = await fetch(url, { redirect: "follow" });
  } catch (e) {
    throw new InstallError(`download failed: ${url} (${e.cause?.message || e.message})`);
  }
  if (!res.ok) throw new InstallError(`download failed: ${url} (HTTP ${res.status})`);
  return Buffer.from(await res.arrayBuffer());
}

// Windows' own tar.exe (bsdtar) reads zips and C:\ paths; a GNU tar earlier on PATH, as in Git
// Bash, takes "C:" for a remote host.
export function tarCommand(platform, env, exists) {
  if (platform !== "win32") return "tar";
  const own = path.win32.join(env.SystemRoot || env.windir || "C:\\Windows", "System32", "tar.exe");
  return exists(own) ? own : "tar";
}

function extract(tar, archive, dest) {
  return new Promise((resolve, reject) => {
    execFile(tar, ["-xf", archive, "-C", dest], (err, _stdout, stderr) => {
      if (!err) return resolve();
      if (err.code === "ENOENT") return reject(new InstallError("tar is required to unpack the release"));
      reject(new InstallError(`tar failed: ${String(stderr).trim() || err.message}`));
    });
  });
}

// Catches a system whose C library is older than the one the binaries need.
function checkRuns(file) {
  return new Promise((resolve, reject) => {
    execFile(file, ["--version"], (err, _stdout, stderr) => {
      if (!err) return resolve();
      const why = String(stderr).trim() || err.message;
      reject(new InstallError(`the prebuilt binaries do not run on this system: ${why}\n${OTHER_ROUTES}`));
    });
  });
}

function run(file, args, cwd, env) {
  return new Promise((resolve, reject) => {
    const child = spawn(file, args, { cwd, env, stdio: "inherit" });
    child.on("error", reject);
    child.on("close", (code) => resolve(code ?? 1));
  });
}

function gitRoot(start) {
  for (let dir = path.resolve(start); ; dir = path.dirname(dir)) {
    if (fs.existsSync(path.join(dir, ".git"))) return dir;
    if (path.dirname(dir) === dir) return null;
  }
}

export function onPath(dir, env, platform) {
  const win = platform === "win32";
  const paths = win ? path.win32 : path.posix;
  const norm = (p) => (win ? paths.resolve(p).toLowerCase() : paths.resolve(p));
  const want = norm(dir);
  return (env.PATH || env.Path || "")
    .split(win ? ";" : ":")
    .map((p) => (win ? p.replace(/^"(.*)"$/, "$1") : p))
    .some((p) => p && norm(p) === want);
}

// Installs the release's binaries: the directory they are in and whether this is Windows.
async function fetchBinaries(opts, ctx) {
  const say = (msg) => ctx.log(`margincode install: ${msg}`);
  const target = targetFor(ctx.platform, ctx.arch);
  if (!target) {
    throw new InstallError(`no prebuilt binary for ${ctx.platform} ${ctx.arch}; build from source: ${BUILD_FROM_SOURCE}`);
  }
  const tag = releaseTag(opts.version, ctx.env, packageVersion());
  const name = archiveName(tag, target);
  const base = `${ctx.env.MARGINCODE_RELEASE_BASE || RELEASES}/${tag}`;
  const dir = path.resolve(ctx.cwd, opts.dir || defaultInstallDir(ctx.platform, ctx.env, ctx.home));
  const bins = binaries(target);

  const tmp = fs.mkdtempSync(path.join(ctx.tmpdir, "margincode-install-"));
  try {
    say(`downloading ${name} (${tag})`);
    const archive = await download(`${base}/${name}`);
    const sumFile = (await download(`${base}/${name}.sha256`)).toString("utf8");
    const expected = sumFile.trim().split(/\s+/)[0].toLowerCase();
    const actual = createHash("sha256").update(archive).digest("hex");
    if (expected !== actual) throw new InstallError(`checksum mismatch for ${name}`);

    const archivePath = path.join(tmp, name);
    fs.writeFileSync(archivePath, archive);
    const out = path.join(tmp, "out");
    fs.mkdirSync(out);
    await extract(tarCommand(ctx.platform, ctx.env, fs.existsSync), archivePath, out);

    const unpacked = path.join(out, archiveStem(tag, target));
    for (const bin of bins) {
      const st = fs.lstatSync(path.join(unpacked, bin), { throwIfNoEntry: false });
      if (!st?.isFile()) throw new InstallError(`the archive has no ${bin}`);
    }
    fs.mkdirSync(dir, { recursive: true });
    const staged = (bin) => path.join(dir, `${bin}.tmp`);
    for (const bin of bins) {
      fs.copyFileSync(path.join(unpacked, bin), staged(bin));
      fs.chmodSync(staged(bin), 0o755);
    }
    try {
      if (!target.windows) await checkRuns(staged("margincode"));
      for (const bin of bins) fs.renameSync(staged(bin), path.join(dir, bin));
    } finally {
      for (const bin of bins) fs.rmSync(staged(bin), { force: true });
    }
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true });
  }
  say(`installed ${bins.join(", ")} into ${dir}`);
  if (!onPath(dir, ctx.env, ctx.platform)) {
    say(target.windows
      ? `${dir} is not on PATH; add it in the user environment variables`
      : `${dir} is not on PATH; add it, e.g.: export PATH="${dir}:$PATH"`);
  }
  return { dir, windows: target.windows };
}

const sayStar = (ctx) =>
  ctx.log(`margincode install: if Margincode helps, a star helps others find it: https://github.com/${REPO}`);

async function start(args, ctx) {
  const { dir, windows } = await fetchBinaries({}, ctx);
  const code = await run(path.join(dir, windows ? "av.exe" : "av"), ["start", ...args], ctx.cwd, ctx.env);
  if (code === 0) sayStar(ctx);
  return code;
}

async function install(opts, ctx) {
  const say = (msg) => ctx.log(`margincode install: ${msg}`);
  const { dir, windows } = await fetchBinaries(opts, ctx);
  let code = 0;
  if (windows) {
    say("Windows gets the CLI only: run the daemon elsewhere (Docker or WSL), set AV_URL, then run: av init");
  } else if (opts["no-init"]) {
    say("next: if a page gave you this line, go back to it. Otherwise, in your project's folder, run: av init");
  } else {
    const repo = gitRoot(ctx.cwd);
    if (!repo) {
      say("next: if a page gave you this line, go back to it. Otherwise, in your project's folder, run: av init");
    } else {
      const args = ["init", ...(opts.for || []).flatMap((a) => ["--for", a])];
      say(`running av ${args.join(" ")} in ${repo}`);
      code = await run(path.join(dir, "av"), args, ctx.cwd, ctx.env);
      if (code !== 0) say(`av init failed (exit ${code}); the binaries are installed, run it again with: av init`);
    }
  }
  sayStar(ctx);
  return code;
}

export async function main(argv, ctx = {}) {
  ctx = {
    platform: process.platform,
    arch: process.arch,
    home: os.homedir(),
    cwd: process.cwd(),
    tmpdir: os.tmpdir(),
    env: process.env,
    log: (line) => process.stderr.write(`${line}\n`),
    ...ctx,
  };
  if (argv[0] === "start" && !argv.includes("--help") && !argv.includes("-h")) {
    // the rest are av's own options: MARGINCODE_INSTALL_DIR and MARGINCODE_VERSION set install's
    if (argv.length >= 3) return attempt(() => start(argv.slice(1), ctx), ctx);
    ctx.log(USAGE);
    return 1;
  }
  let parsed;
  try {
    parsed = parseArgs({
      args: argv,
      allowPositionals: true,
      options: {
        for: { type: "string", multiple: true },
        dir: { type: "string" },
        version: { type: "string" },
        "no-init": { type: "boolean" },
        help: { type: "boolean", short: "h" },
      },
    });
  } catch (e) {
    ctx.log(`margincode install: ${e.message}`);
    ctx.log(USAGE);
    return 1;
  }
  const { values, positionals } = parsed;
  if (values.help || positionals.length === 0) {
    ctx.log(USAGE);
    return values.help ? 0 : 1;
  }
  if (positionals.length !== 1 || positionals[0] !== "install") {
    ctx.log(USAGE);
    return 1;
  }
  return attempt(() => install(values, ctx), ctx);
}

async function attempt(work, ctx) {
  try {
    return await work();
  } catch (e) {
    if (!(e instanceof InstallError)) throw e;
    ctx.log(`margincode install: ${e.message}`);
    return 1;
  }
}
