"""Writes the Colab notebook of this test: `colab.py OUT.ipynb`. It carries this directory with it."""
import base64
import io
import json
import sys
import tarfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
COMMIT = "ea98fdc"

buf = io.BytesIO()
with tarfile.open(fileobj=buf, mode="w:gz") as tar:
    for f in sorted(HERE.rglob("*")):
        if f.is_file() and "__pycache__" not in f.parts and f.suffix != ".ipynb":
            tar.add(f, f.relative_to(HERE))
files = base64.b64encode(buf.getvalue()).decode()

INTRO = """# Do notes an agent wrote itself help the next agent?

The same coding tasks with no notes, with a notes file, and with Margincode, on an open model on this GPU.

1. **Runtime > Change runtime type > A100 GPU**, then Save.
2. **Runtime > Run all**, and allow Google Drive when it asks. The results are kept there, in `own-notes`.
3. Keep this tab open. If the runtime stops, do 1 and 2 again: it goes on where it was.

It uses no key, and nothing leaves this machine but downloads and the copy in your Drive. It uses compute units while it
runs; the last cell gives the GPU back. **Runtime > Disconnect and delete runtime** stops it at any time."""

SETUP = f"""import os, subprocess
gpu = subprocess.run(['nvidia-smi', '--query-gpu=name,memory.total', '--format=csv,noheader'], capture_output=True, text=True).stdout
print(gpu or 'no GPU')
assert gpu and int(gpu.split(',')[1].split()[0]) > 35000, 'Choose the A100 GPU first: Runtime > Change runtime type'
from google.colab import drive
drive.mount('/content/drive')
SRC, DRIVE = '/opt/open-margincode', '/content/drive/MyDrive/own-notes'
if not os.path.exists(SRC):
    subprocess.run(['git', 'clone', '-q', 'https://github.com/margincode-dev/open-margincode', SRC], check=True)
    subprocess.run(['git', '-C', SRC, 'checkout', '-q', '{COMMIT}'], check=True)
import base64, io, tarfile
tarfile.open(fileobj=io.BytesIO(base64.b64decode(FILES))).extractall(SRC + '/bench/own-notes', filter='data')
!bash {{SRC}}/bench/own-notes/setup.sh qwen3.8:27b-q8_0
!mkdir -p /srv/results {{DRIVE}} && cp -rn {{DRIVE}}/. /srv/results/"""

RUN = """M = 'qwen3.8:27b-q8_0'
env = dict(HOME='/srv', LANG='C.UTF-8', PATH=os.environ['PATH'], PYTHONDONTWRITEBYTECODE='1',
           ANTHROPIC_BASE_URL='http://127.0.0.1:11434', ANTHROPIC_AUTH_TOKEN='ollama', ANTHROPIC_DEFAULT_HAIKU_MODEL=M,
           ANTHROPIC_SMALL_FAST_MODEL=M, CLAUDE_CODE_SUBAGENT_MODEL=M, DISABLE_AUTOUPDATER='1',
           CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC='1')
def step(name):
    cmd = ['python3', '-u', SRC + '/bench/own-notes/run.py', name, '--model', M, '--local', '--hours', '7',
           '--out', '/srv/results', '--save-to', DRIVE]
    with subprocess.Popen(cmd, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True) as p:
        for line in p.stdout:
            print(line, end='')
    return p.returncode == 0
finished = all(step(s) for s in ('smoke', 'gate', 'main'))"""

END = """if finished:
    !cd {SRC}/bench/own-notes && python3 analyze.py /srv/results/qwen3827bq80 --transcripts /srv/bench-work/runs | tee {DRIVE}/result.md
drive.flush_and_unmount()
from google.colab import runtime
runtime.unassign()"""


def code(text, title):
    return {"cell_type": "code", "execution_count": None, "outputs": [], "source": f"#@title {title}\n{text}",
            "metadata": {"cellView": "form"}}


Path(sys.argv[1]).write_text(json.dumps({
    "nbformat": 4, "nbformat_minor": 0,
    "metadata": {"accelerator": "GPU", "colab": {"gpuType": "A100", "provenance": []},
                 "kernelspec": {"name": "python3", "display_name": "Python 3"}},
    "cells": [{"cell_type": "markdown", "metadata": {}, "source": INTRO},
              code(f"FILES = '{files}'", "The test's own files"),
              code(SETUP, "Set up (about 20 minutes)"),
              code(RUN, "Trial, gate and test"),
              code(END, "Result, and give the GPU back")]}, indent=1))
