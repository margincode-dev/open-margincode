"""harness.py PLUGIN_DIR SCRIPT: loads the Hermes plugin, plays the script's steps in one session
and prints one JSON document of what the plugin declared and answered.

script: {session: {session_id, cwd, fork_origin?, delegated_child?}, set?: {NAME: value},
         steps: [{hook, event} | {tool, args} | {available: tool} | {sh: command}]}
"""

import importlib.util
import json
import subprocess
import sys
import time
from pathlib import Path

from hermes_sdk import ToolError
from hermes_sdk.testing import FakeServices, FakeSession, TestHost

folder, script = Path(sys.argv[1]), json.loads(Path(sys.argv[2]).read_text())
spec = importlib.util.spec_from_file_location(
    "margincode_plugin", folder / "__init__.py", submodule_search_locations=[str(folder)]
)
module = importlib.util.module_from_spec(spec)
sys.modules[spec.name] = module
spec.loader.exec_module(module)
for name, value in script.get("set", {}).items():
    assert hasattr(module, name), name
    setattr(module, name, value)


def play(host, step):
    if "hook" in step:
        [answer] = host.fire_hook(step["hook"], step["event"])
        return answer
    if "available" in step:
        return host.is_tool_available(step["available"])
    if "sh" in step:
        return subprocess.run(step["sh"], shell=True, check=True, text=True, capture_output=True).stdout
    answer = host.call_tool(step["tool"], step["args"])
    return {"error": answer.message} if isinstance(answer, ToolError) else answer


answers, seconds = [], []
session = FakeSession(**script["session"])
with TestHost(module.plugin, services=FakeServices(session=session)) as host:
    for step in script["steps"]:
        began = time.monotonic()
        answers.append(play(host, step))
        seconds.append(time.monotonic() - began)
print(json.dumps({
    "hooks": sorted({s.hook.name for s in module.plugin.subscriptions}),
    "tools": sorted(t.name for t in module.plugin.tools),
    "answers": answers,
    "seconds": seconds,
}))
