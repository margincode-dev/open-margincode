"""The part of Hermes Agent 1.1.0's plugin SDK (`API_VERSION` 0.1.0-beta) that
integrations/hermes uses, for tests on a machine without Hermes. Seen on 2026-12-24;
`AV_TEST_HERMES_PYTHON` runs the same tests on the real one (tests/cli/hermes.rs)."""

from types import SimpleNamespace

from .hooks import AddContext, ContinueTurn, Hook, ReplaceResult

session = SimpleNamespace(close=Hook("on_session_finalize"))
tool = SimpleNamespace(transform_result=Hook("transform_tool_result", ReplaceResult))
turn = SimpleNamespace(
    before_start=Hook("pre_llm_call", AddContext),
    before_verify=Hook("pre_verify", ContinueTurn),
)


class HookContext(SimpleNamespace):
    pass


class ToolCall(SimpleNamespace):
    pass


class ToolError:
    def __init__(self, message, details=None):
        self.message = message


class Plugin:
    def __init__(self):
        self.tools, self.subscriptions = [], []

    def tool(self, fn=None, *, available=None, summary=""):
        def declare(fn):
            assert fn.__doc__, "a tool's docstring is its description"
            self.tools.append(SimpleNamespace(name=fn.__name__, available=available, run=fn))
            return fn

        return declare if fn is None else declare(fn)

    def on(self, hook):
        def subscribe(fn):
            self.subscriptions.append(SimpleNamespace(hook=hook, callback=fn))
            return fn

        return subscribe

    def skill(self, name, path, description=""):
        pass
