from dataclasses import dataclass


@dataclass(frozen=True)
class AddContext:
    text: str


@dataclass(frozen=True)
class ContinueTurn:
    message: str


@dataclass(frozen=True)
class ReplaceResult:
    text: str


@dataclass(frozen=True)
class Hook:
    name: str
    action: type | None = None


def lower(hook, result):
    """What Hermes receives for a callback's answer; it refuses any other answer."""
    if result is None:
        return None
    if type(result) is not hook.action or not all(type(v) is str for v in vars(result).values()):
        raise TypeError(f"{hook.name}: wrong action")
    if isinstance(result, AddContext):
        return {"context": result.text}
    if isinstance(result, ContinueTurn):
        return {"action": "continue", "message": result.message}
    return result.text
