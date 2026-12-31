"""Subject lines for the shop's transactional email."""

from dataclasses import dataclass

SHOP = "Fern & Field"

TEMPLATES = {
    "confirmed": "Your order {number} is confirmed",
    "shipped": "Your order {number} is on its way",
    "delayed": "Your order {number} is running late",
    "refunded": "We have refunded order {number}",
}


@dataclass
class Notice:
    """Something to tell a customer about an order."""

    kind: str
    number: str
    first_name: str = ""
    item: str = ""
    urgent: bool = False


def tidy(text):
    """Collapse runs of whitespace, including newlines, into single spaces."""
    return " ".join(text.split())


def greeting_name(first_name):
    """The customer's name as it should open a subject, or an empty string."""
    name = tidy(first_name)
    if name.islower() or name.isupper():
        name = name.title()
    return name


def subject_for(notice):
    """Build the subject line for a notice."""
    if notice.kind not in TEMPLATES:
        raise ValueError(f"unknown notice kind: {notice.kind}")
    subject = TEMPLATES[notice.kind].format(number=notice.number)
    item = tidy(notice.item)
    if item:
        subject = f"{subject}: {item}"
    name = greeting_name(notice.first_name)
    if name:
        subject = f"{name}, {subject[0].lower()}{subject[1:]}"
    if notice.urgent:
        subject = f"[Action needed] {subject}"
    if len(subject) > 60:
        subject = subject[:59].rstrip() + "…"
    return subject


def sender():
    """The display name mail is sent under."""
    return f"{SHOP} orders"


def preview(notices):
    """The inbox listing the support team checks before a send."""
    return [f"{sender()} | {subject_for(notice)}" for notice in notices]


def is_mailable(notice):
    """Whether there is enough to send this notice at all."""
    return notice.kind in TEMPLATES and bool(tidy(notice.number))
