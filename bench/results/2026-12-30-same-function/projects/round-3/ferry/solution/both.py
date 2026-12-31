"""Loading the car deck of a small ferry. Lengths are in centimetres, weights in kilograms."""

from dataclasses import dataclass

GAP_CM = 50


@dataclass
class Vehicle:
    """A booked vehicle waiting on the quay."""

    plate: str
    length_cm: int
    weight_kg: int
    emergency: bool = False


@dataclass
class Deck:
    """The car deck: total lane length and the weight it may carry."""

    lane_cm: int
    max_kg: int


def space_needed(vehicle):
    """Lane length a vehicle takes, including the gap behind it."""
    return vehicle.length_cm + GAP_CM


def plan_loading(deck, queue):
    """Split the queue into vehicles that board and vehicles that wait.

    The queue is in booking order. A vehicle that does not fit waits,
    and shorter ones behind it may still board.
    """
    boarded, waiting = [], []
    free_cm = deck.lane_cm
    free_kg = deck.max_kg
    for vehicle in sorted(queue, key=lambda v: not v.emergency):
        if space_needed(vehicle) <= free_cm and vehicle.weight_kg <= free_kg:
            boarded.append(vehicle)
            free_cm -= space_needed(vehicle)
            free_kg -= vehicle.weight_kg
        else:
            waiting.append(vehicle)
    return boarded, waiting


def total_weight(vehicles):
    """Combined weight of the vehicles."""
    return sum(v.weight_kg for v in vehicles)


def used_length(vehicles):
    """Lane length taken by the vehicles."""
    return sum(space_needed(v) for v in vehicles)


def manifest(deck, queue):
    """Printable list of who boards and who waits."""
    boarded, waiting = plan_loading(deck, queue)
    lines = [f"BOARD {v.plate}" for v in boarded]
    lines += [f"WAIT {v.plate}" for v in waiting]
    return "\n".join(lines)
