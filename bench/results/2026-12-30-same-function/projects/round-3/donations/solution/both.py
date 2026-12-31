"""Totals for a charity's fundraising campaigns. Money is in whole pence."""

from dataclasses import dataclass


@dataclass
class Gift:
    """One donation."""

    donor: str
    campaign: str
    pence: int
    declared: bool = False
    refunded: bool = False


def parse_gift(row):
    """Build a Gift from a CSV row already split into strings."""
    donor, campaign, amount, declared = row[:4]
    pounds, _, pence = amount.partition(".")
    total = int(pounds) * 100 + int(pence.ljust(2, "0") or 0)
    return Gift(donor.strip(), campaign.strip(), total, declared.strip() == "yes")


def campaign_total(gifts, campaign, match_limit=0):
    """What the campaign has raised.

    Refunded gifts do not count.
    Declared gifts also bring in 25% tax reclaim. A sponsor matches what
    donors gave, without the reclaim, up to `match_limit`.
    """
    total = reclaim = 0
    for gift in gifts:
        if gift.campaign != campaign:
            continue
        if gift.refunded:
            continue
        total += gift.pence
        if gift.declared:
            reclaim += gift.pence * 25 // 100
    return total + reclaim + min(total, match_limit)


def donors(gifts, campaign):
    """Names of everyone with a gift that still stands, sorted."""
    return sorted({g.donor for g in gifts if g.campaign == campaign and not g.refunded})


def largest_gift(gifts, campaign):
    """The biggest standing gift, or None."""
    standing = [g for g in gifts if g.campaign == campaign and not g.refunded]
    return max(standing, key=lambda g: g.pence, default=None)


def refund(gifts, donor, campaign):
    """Mark a donor's gifts to a campaign as refunded and return how many."""
    count = 0
    for gift in gifts:
        if gift.donor == donor and gift.campaign == campaign and not gift.refunded:
            gift.refunded = True
            count += 1
    return count


def pounds(pence):
    """Render pence as pounds, e.g. 1205 -> '£12.05'."""
    whole, part = divmod(pence, 100)
    return f"£{whole:,}.{part:02d}"


def progress(gifts, campaign, target):
    """Whole percent of the target reached."""
    return campaign_total(gifts, campaign) * 100 // target


def poster(gifts, campaign):
    """The line for the thermometer poster."""
    raised = pounds(campaign_total(gifts, campaign))
    return f"{campaign}: {raised} from {len(donors(gifts, campaign))} donors"
