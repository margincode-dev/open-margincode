"""Valve times for a small market garden's drip irrigation."""

import math
from dataclasses import dataclass
from datetime import datetime, timedelta

SOAK = timedelta(minutes=15)


@dataclass
class Zone:
    """One valve and the bed it waters."""

    name: str
    area_m2: float
    flow_lpm: float
    crop_factor: float = 1.0
    max_cycle_min: int = 20


@dataclass
class Opening:
    """One stretch during which a valve is open."""

    zone: str
    start: datetime
    end: datetime


def run_minutes(zone, et_mm, rain_mm):
    """Whole minutes of watering that make up what rain did not supply."""
    need_mm = et_mm * zone.crop_factor - rain_mm
    if need_mm <= 0:
        return 0
    return math.ceil(need_mm * zone.area_m2 / zone.flow_lpm)


def valve_plan(zones, start, et_mm, rain_mm, stop_by=None):
    """Open the valves one after another, beginning at `start`."""
    plan = []
    clock = start
    for zone in zones:
        minutes = run_minutes(zone, et_mm, rain_mm)
        if minutes == 0:
            continue
        begin = clock
        cycles = []
        while minutes > 0:
            length = min(minutes, zone.max_cycle_min)
            end = begin + timedelta(minutes=length)
            cycles.append(Opening(zone.name, begin, end))
            minutes -= length
            begin = end + SOAK
        if stop_by is not None and end > stop_by:
            continue
        plan.extend(cycles)
        clock = end
    return plan


def open_minutes(plan, zone_name):
    """Total minutes one valve is open in a plan."""
    spans = (o.end - o.start for o in plan if o.zone == zone_name)
    return int(sum(spans, timedelta()).total_seconds() // 60)


def finish_time(plan, start):
    """When the last valve closes; `start` if nothing opens."""
    return max((o.end for o in plan), default=start)


def format_plan(plan):
    """The plan as lines for the controller log."""
    return [f"{o.start:%H:%M}-{o.end:%H:%M} {o.zone}" for o in plan]
