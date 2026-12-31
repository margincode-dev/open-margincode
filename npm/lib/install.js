import { createHash } from "node:crypto";
import { execFile, spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { parseArgs } from "node:util";

const REPO = "margincode-dev/open-margincode";
const RELEASES = `https://github.com/${REPO}/releases/download`;
const BUILD_FROM_SOURCE = "cargo build --release -p margincode-cli -p margincode-daemon";
const WSL_LINE = "curl -fsSL https://open.margincode.dev/install.sh | sh";
const OTHER_ROUTES = `Docker and building from source: https://github.com/${REPO}/blob/main/docs/install.md`;

export const USAGE = `usage: npx margincode@latest install [--for AGENT]... [--dir PATH] [--version TAG] [--no-init]
       npx --yes margincode@latest start URL CODE [--for AGENT] [--notes-only] [--yes]

install downloads margincode, av and margincode-daemon from the GitHub release of ${REPO},
checks their SHA-256, installs them, then runs \`av init\` when the current directory is in a
git repository (--for is passed to it; --no-init skips it).

start (the line a Margincode board gives you) installs them the same way, then runs
\`av start\` with the same arguments: it signs in, sends this project and starts your agent.

  --dir PATH      where the binaries go (else MARGINCODE_INSTALL_DIR, else ~/.local/bin;
                  on Windows %LOCALAPPDATA%\\margincode\\bin); one that is not on PATH is
                  added (your shell's start-up file; the user PATH on Windows),
                  unless MARGINCODE_NO_MODIFY_PATH=1 is set
  --version TAG   a release tag such as release/0.0.20 (else MARGINCODE_VERSION, else the
                  release of this package's version)`;

// What is left to do on Windows, which has no server of its own.
const WINDOWS_NEXT = `
One step is left: the memory is kept by a small server, which has no Windows version. Pick one:

  WSL (Linux inside Windows), with your agent there too. In a WSL terminal, in your project's folder:
    ${WSL_LINE}
    av init

  Docker Desktop, with your agent here on Windows. Start the server, then run \`av init\` in a new terminal:
    docker run -d --name margincode -p 127.0.0.1:7420:7420 -e AV_LISTEN_OPEN=1 -v margincode:/data ghcr.io/${REPO}

  More: https://github.com/${REPO}/blob/main/docs/install.md#windows
`;

const BLOCKED = `If av is running, close it and run this again. If not, security software such as Microsoft Defender or Bitdefender may have
stopped it: av is not signed yet. Leave the protection on and use WSL (Linux inside Windows), with your agent
there too. In a WSL terminal: ${WSL_LINE}`;

class InstallError extends Error {}

const blocked = (bin, dir, e) =>
  new InstallError(`Windows did not let ${bin} be put in ${dir} (${e.code || e.message}). ${BLOCKED}`);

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

// Without Node of its own, WSL finds Windows' npx, which runs this as a Windows program: npm notes
// the folder it was started in, because cmd.exe cannot stay in it.
export function fromWsl(platform, env, cwd) {
  const wsl = /^[\\/]{2}(\?\\UNC\\)?(wsl\.localhost|wsl\$)[\\/]/i;
  return platform === "win32" && [env.INIT_CWD, cwd].some((dir) => wsl.test(dir || ""));
}

// The start-up file every new terminal of the person's shell reads, as scripts/install.sh picks it.
export function startFile(platform, env, home) {
  const shell = path.posix.basename(env.SHELL || "");
  if (shell === "zsh") return path.join(env.ZDOTDIR || home, ".zshrc");
  if (shell !== "bash") return null;
  if (platform !== "darwin") return path.join(home, ".bashrc");
  const login = [".bash_profile", ".bash_login", ".profile"].map((f) => path.join(home, f));
  return login.find((f) => fs.existsSync(f)) || login[0];
}

// Puts `line` in that file once; the file, or null when it was left alone. `av uninstall` takes
// out what this writes.
function addToPath(line, ctx) {
  const file = startFile(ctx.platform, ctx.env, ctx.home);
  if (!file || ctx.env.MARGINCODE_NO_MODIFY_PATH === "1") return null;
  try {
    const old = fs.existsSync(file) ? fs.readFileSync(file, "utf8") : "";
    if (!old.split("\n").includes(line)) fs.appendFileSync(file, `\n# margincode\n${line}\n`);
    return file;
  } catch {
    return null;
  }
}

// The same on Windows: the folder first in the user's PATH in the registry, as scripts/install.ps1
// does it and for its reasons. PowerShell takes it from the environment: a folder's name is no code.
export const WINDOWS_PATH = `
$ErrorActionPreference = 'Stop'
$dir = $env:MARGINCODE_NEW_PATH_DIR
$key = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey('Environment')
try {
  $path = [string]$key.GetValue('Path', '', [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
  $entries = @($path -split ';' | Where-Object { $_.Trim() })
  $rest = @($entries | Where-Object {
    [Environment]::ExpandEnvironmentVariables($_.Trim().Trim([char]34)).Replace('/', '\\').TrimEnd('\\') -ne $dir
  })
  $kind = [Microsoft.Win32.RegistryValueKind]::ExpandString
  if ($key.GetValueNames() -contains 'Path') { $kind = $key.GetValueKind('Path') }
  $key.SetValue('Path', ((@($dir) + $rest) -join ';'), $kind)
  [Environment]::SetEnvironmentVariable('MARGINCODE_INSTALL_BROADCAST', '1', 'User')
  [Environment]::SetEnvironmentVariable('MARGINCODE_INSTALL_BROADCAST', $null, 'User')
} finally { $key.Close() }
`;

function addToWindowsPath(dir, env) {
  const args = ["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", WINDOWS_PATH];
  return new Promise((resolve) => {
    const opts = { env: { ...env, MARGINCODE_NEW_PATH_DIR: dir }, timeout: 30_000 };
    execFile("powershell", args, opts, (err) => resolve(!err)).stdin?.end();
  });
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

// Installs the release's binaries: the directory they are in, whether this is Windows, and the
// line this terminal needs to find them, if any.
async function fetchBinaries(opts, ctx) {
  const say = (msg) => ctx.log(`margincode install: ${msg}`);
  const target = targetFor(ctx.platform, ctx.arch);
  if (!target) {
    throw new InstallError(`no prebuilt binary for ${ctx.platform} ${ctx.arch}; build from source: ${BUILD_FROM_SOURCE}`);
  }
  if (fromWsl(ctx.platform, ctx.env, ctx.cwd)) {
    throw new InstallError(
      `nothing was installed: this npx is the Windows one, and you are in WSL. Paste this in the WSL terminal instead:\n\n    ${opts.wslLine || WSL_LINE}\n`,
    );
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
      if (!st?.isFile()) throw new InstallError(`the archive has no ${bin}${target.windows ? `. ${BLOCKED}` : ""}`);
    }
    fs.mkdirSync(dir, { recursive: true });
    const staged = (bin) => path.join(dir, `${bin}.tmp`);
    for (const bin of bins) {
      try {
        fs.copyFileSync(path.join(unpacked, bin), staged(bin));
        fs.chmodSync(staged(bin), 0o755);
      } catch (e) {
        throw target.windows ? blocked(bin, dir, e) : e;
      }
    }
    try {
      if (!target.windows) await checkRuns(staged("margincode"));
      for (const bin of bins) {
        try {
          fs.renameSync(staged(bin), path.join(dir, bin));
        } catch (e) {
          throw target.windows ? blocked(bin, dir, e) : e;
        }
      }
    } finally {
      for (const bin of bins) fs.rmSync(staged(bin), { force: true });
    }
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true });
  }
  say(`installed ${bins.join(", ")} into ${dir}`);
  const found = onPath(dir, ctx.env, ctx.platform);
  if (target.windows) {
    const added = !found && ctx.env.MARGINCODE_NO_MODIFY_PATH !== "1" && (await ctx.addToWindowsPath(dir, ctx.env));
    if (added) say(`added ${dir} to your user PATH: a new terminal finds av`);
    else if (!found) say(`${dir} is not on PATH; add it in the user environment variables`);
  }
  if (found || target.windows) return { dir, windows: target.windows };
  const line = `export PATH="${dir}:$PATH"`;
  const file = addToPath(line, ctx);
  say(file
    ? `added ${dir} to PATH in ${file}: a new terminal finds av`
    : `${dir} is not on PATH: add the line below to your shell's start-up file`);
  return { dir, windows: false, line };
}

const sayAsk = (ctx) =>
  ctx.log(`margincode install: stuck, or a question? Ask us: https://github.com/${REPO}/discussions`);

const sayStar = (ctx) =>
  ctx.log(`margincode install: if Margincode helps, a star helps others find it: https://github.com/${REPO}`);

// The last thing on the screen: an installer cannot change the terminal it was started from.
function sayLine(line, ctx) {
  if (!line) return;
  ctx.log("margincode install: to use av in this terminal, run this line first:");
  ctx.log(`\n    ${line}\n`);
}

async function start(args, ctx) {
  const wslLine = `${WSL_LINE} -s -- start ${args.join(" ")}`;
  const { dir, windows, line } = await fetchBinaries({ wslLine }, ctx);
  const code = await run(path.join(dir, windows ? "av.exe" : "av"), ["start", ...args], ctx.cwd, ctx.env);
  if (code === 0) sayStar(ctx);
  sayLine(line, ctx);
  return code;
}

async function install(opts, ctx) {
  const say = (msg) => ctx.log(`margincode install: ${msg}`);
  const { dir, windows, line } = await fetchBinaries(opts, ctx);
  let code = 0;
  if (windows) {
    ctx.log(WINDOWS_NEXT);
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
  sayAsk(ctx);
  sayStar(ctx);
  sayLine(line, ctx);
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
    addToWindowsPath,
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
