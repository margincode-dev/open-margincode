"""Who may do what with a shared document."""

from dataclasses import dataclass, field

ALL_ACTIONS = frozenset({"read", "comment", "write", "delete"})
OWNER_ACTIONS = frozenset({"read", "comment", "write", "delete"})


@dataclass
class User:
    """A person with their group memberships."""

    name: str
    is_admin: bool = False
    groups: tuple = ()


@dataclass
class Document:
    """A document and its sharing settings."""

    title: str
    owner: str
    public_actions: frozenset = frozenset()
    group_actions: dict = field(default_factory=dict)
    archived: bool = False


def check_action(action):
    """Raise ValueError for an action that does not exist."""
    if action not in ALL_ACTIONS:
        raise ValueError(f"unknown action: {action}")


def can(user, action, doc):
    """Return True when `user` may perform `action` on `doc`."""
    check_action(action)
    allowed = set(ALL_ACTIONS if user.is_admin else doc.public_actions)
    if user.name == doc.owner:
        allowed |= OWNER_ACTIONS
    for group in user.groups:
        allowed |= set(doc.group_actions.get(group, ()))
    if doc.archived:
        allowed -= {"write", "delete"}
    return action in allowed


def readable(user, docs):
    """The titles of the documents `user` may read."""
    return [d.title for d in docs if can(user, "read", d)]


def allowed_actions(user, doc):
    """Every action `user` may perform on `doc`, sorted."""
    return sorted(a for a in ALL_ACTIONS if can(user, a, doc))


def publish(doc, actions=("read",)):
    """Open the document to everyone for the given actions."""
    for action in actions:
        check_action(action)
    doc.public_actions = frozenset(actions)


def owned_by(docs, name):
    """Documents belonging to `name`."""
    return [d for d in docs if d.owner == name]
