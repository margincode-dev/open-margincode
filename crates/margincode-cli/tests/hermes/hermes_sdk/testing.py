from types import SimpleNamespace

from . import HookContext, ToolCall
from .hooks import lower


class FakeSession(SimpleNamespace):
    def __init__(self, session_id="", *, cwd="", fork_origin="", delegated_child=False):
        super().__init__(session_id=session_id, cwd=str(cwd), fork_origin=fork_origin)
        self._child = delegated_child

    def in_delegated_child(self, *, include_subprocesses=False):
        return self._child


class FakeServices(SimpleNamespace):
    def __init__(self, *, session):
        super().__init__(session=session)


class TestHost:
    def __init__(self, plugin, *, services):
        self.plugin, self.session = plugin, services.session

    def __enter__(self):
        return self

    def __exit__(self, *exc):
        pass

    def _tool(self, name):
        return next(t for t in self.plugin.tools if t.name == name)

    def is_tool_available(self, name):
        available = self._tool(name).available
        return available is None or available() is True

    def call_tool(self, name, arguments):
        ctx = ToolCall(session=self.session, session_id=self.session.session_id)
        return self._tool(name).run(ctx, **arguments)

    def fire_hook(self, name, event):
        ctx = HookContext(session=self.session)
        return [
            lower(sub.hook, sub.callback(ctx, SimpleNamespace(**event)))
            for sub in self.plugin.subscriptions
            if sub.hook.name == name
        ]
