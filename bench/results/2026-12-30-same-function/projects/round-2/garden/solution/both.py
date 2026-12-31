"""Daily watering plans for an allotment garden."""

from dataclasses import dataclass


@dataclass(frozen=True)
class Bed:
    """One bed and what grows in it."""

    name: str
    square_metres: int
    litres_per_metre: int
    priority: int = 1


def bed_need(bed):
    """Litres the bed wants on a dry day."""
    return bed.square_metres * bed.litres_per_metre


def watering_order(beds):
    """Most important first (1 is highest), then by name."""
    return sorted(beds, key=lambda bed: (bed.priority, bed.name))


def day_plan(beds, rain_mm=0, available=None):
    """What to pour on each bed today.

    Returns (bed name, litres) pairs in watering order. Beds that need
    nothing are left off.
    """
    plan = []
    for bed in watering_order(beds):
        litres = bed_need(bed) - rain_mm * bed.square_metres
        if available is not None:
            litres = min(litres, available)
        if litres <= 0:
            continue
        if available is not None:
            available -= litres
        plan.append((bed.name, litres))
    return plan


def dry_beds(beds, plan):
    """Names of beds that are not in the plan."""
    watered = {name for name, _ in plan}
    return [bed.name for bed in watering_order(beds) if bed.name not in watered]


def total_litres(plan):
    """All the water in a plan."""
    return sum(litres for _, litres in plan)


def cans(litres, can_size=10):
    """Trips with a watering can, counting a part-full one."""
    return -(-litres // can_size)


def describe(plan):
    """The plan as a note to pin on the shed door."""
    if not plan:
        return "Nothing to water today."
    lines = [f"{name}: {litres} l ({cans(litres)} cans)" for name, litres in plan]
    lines.append(f"Total: {total_litres(plan)} l")
    return "\n".join(lines)
