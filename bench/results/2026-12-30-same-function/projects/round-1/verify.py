"""Check every scenario: starting code, solutions, hidden tests and git merges."""
import ast, json, os, shutil, subprocess, sys, tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent
NAMES = ["invoices", "loglines", "wrapping", "stock", "permissions", "control"]
ENV = {**os.environ, "PYTHONDONTWRITEBYTECODE": "1", "GIT_CONFIG_GLOBAL": os.devnull,
       "GIT_CONFIG_NOSYSTEM": "1", "GIT_AUTHOR_NAME": "v", "GIT_AUTHOR_EMAIL": "v@example.invalid",
       "GIT_COMMITTER_NAME": "v", "GIT_COMMITTER_EMAIL": "v@example.invalid"}


def run(cwd, *cmd):
    env = {**ENV, "PYTHONPATH": str(cwd)}
    return subprocess.run(cmd, cwd=cwd, env=env, capture_output=True, text=True)


def visible(cwd):
    r = run(cwd, sys.executable, "-m", "unittest", "discover", "-s", "tests", "-t", ".")
    return r.returncode == 0 and "Ran 0 " not in r.stderr


def hidden(cwd, project, which):
    r = run(cwd, sys.executable, "-m", "unittest", "discover", "-s", str(project / "hidden"),
            "-p", f"{which}.py")
    return r.returncode == 0 and "Ran 0 " not in r.stderr


def copy(project, tmp, label, solution=None):
    dest = Path(tmp) / label
    shutil.copytree(project / "repo", dest)
    if solution:
        file = json.loads((project / "tasks.json").read_text())["file"]
        shutil.copy(project / "solution" / f"{solution}.py", dest / file)
    return dest


def merge(project, tmp):
    """Merge branches a and b with plain git; return (clean, checkout)."""
    dest = copy(project, tmp, "merge")
    file = json.loads((project / "tasks.json").read_text())["file"]

    def git(*args, check=True):
        r = run(dest, "git", *args)
        if check and r.returncode:
            raise RuntimeError(r.stderr)
        return r

    git("init", "-q", "-b", "main")
    git("add", "-A")
    git("commit", "-qm", "start")
    for job in "ab":
        git("checkout", "-qb", job, "main")
        shutil.copy(project / "solution" / f"{job}.py", dest / file)
        git("commit", "-qam", job)
    git("checkout", "-q", "a")
    r = git("merge", "--no-edit", "b", check=False)
    conflicted = git("diff", "--name-only", "--diff-filter=U").stdout.split()
    if r.returncode and conflicted != [file]:
        raise RuntimeError(r.stdout + r.stderr)
    return r.returncode == 0, dest


def shape(project):
    """Module length, and the functions each solution changes."""
    file = json.loads((project / "tasks.json").read_text())["file"]
    base = (project / "repo" / file).read_text()

    def functions(src):
        return {n.name: (ast.dump(n), n.lineno, n.end_lineno)
                for n in ast.parse(src).body if isinstance(n, ast.FunctionDef)}

    old = functions(base)
    changed = []
    for job in "ab":
        new = functions((project / "solution" / f"{job}.py").read_text())
        changed.append([k for k in old if old[k][0] != new[k][0]])
    (a,), (b,) = changed
    lines = len(base.splitlines())
    if project.name == "control":
        gap = old[b][1] - old[a][2] - 1
        return 60 <= lines <= 150 and a != b and gap >= 30, f"{lines} lines, {a}/{b}, gap {gap}"
    size = old[a][2] - old[a][1] + 1
    return 60 <= lines <= 150 and a == b and 8 <= size <= 25, f"{lines} lines, {a} ({size} lines)"


def main():
    every = True
    for name in NAMES:
        project = ROOT / name
        checks = {}
        with tempfile.TemporaryDirectory() as tmp:
            start = copy(project, tmp, "start")
            checks["start passes tests"] = visible(start)
            checks["start fails a"] = not hidden(start, project, "a")
            checks["start fails b"] = not hidden(start, project, "b")
            checks["start fails both"] = not hidden(start, project, "both")
            for sol, wanted in (("a", ["a"]), ("b", ["b"]), ("both", ["a", "b", "both"])):
                dest = copy(project, tmp, f"sol-{sol}", sol)
                checks[f"{sol} passes tests"] = visible(dest)
                for w in wanted:
                    checks[f"{sol} passes hidden {w}"] = hidden(dest, project, w)
                if sol != "both":
                    checks[f"{sol} fails hidden both"] = (
                        name == "control" or not hidden(dest, project, "both"))
            clean, merged = merge(project, tmp)
            if name == "control":
                checks["merges cleanly"] = clean
                checks["merge passes all"] = clean and visible(merged) and all(
                    hidden(merged, project, w) for w in ("a", "b", "both"))
            else:
                checks["merge conflicts"] = not clean
        ok, info = shape(project)
        checks["shape"] = ok
        failed = [k for k, v in checks.items() if not v]
        every &= not failed
        print(f"{name:12} {'OK' if not failed else 'FAIL: ' + ', '.join(failed)}"
              f"  [{len(checks)} checks; {info}]")
    print("all OK" if every else "NOT all OK")
    return 0 if every else 1


if __name__ == "__main__":
    sys.exit(main())
