"""A tiny daily job scheduler. All times are naive local times."""

from dataclasses import dataclass
from datetime import datetime, timedelta


@dataclass
class Job:
    """A job that runs once a day."""

    name: str
    hour: int
    minute: int = 0
    paused: bool = False
    weekdays_only: bool = False
    timeout_minutes: int = 0


def next_run(job, now):
    """The first run strictly after `now`, or None for a paused job."""
    if job.paused:
        return None
    run = now.replace(hour=job.hour, minute=job.minute, second=0, microsecond=0)
    if run <= now:
        run += timedelta(days=1)
    while job.weekdays_only and run.weekday() >= 5:
        run += timedelta(days=1)
    return run


def validate(job):
    """Return a list of problems with a job; empty means fine."""
    problems = []
    if not job.name.strip():
        problems.append("name is empty")
    if not 0 <= job.hour <= 23:
        problems.append("hour out of range")
    if not 0 <= job.minute <= 59:
        problems.append("minute out of range")
    if job.timeout_minutes < 0:
        problems.append("timeout is negative")
    return problems


def upcoming(jobs, now):
    """(time, name) of the next run of every active job, soonest first."""
    runs = []
    for job in jobs:
        run = next_run(job, now)
        if run is not None:
            runs.append((run, job.name))
    return sorted(runs)


def due_between(jobs, start, end):
    """Names of jobs whose next run after `start` is no later than `end`."""
    return [name for run, name in upcoming(jobs, start) if run <= end]


def parse_time(text):
    """Parse 'HH:MM' into (hour, minute)."""
    parsed = datetime.strptime(text, "%H:%M")
    return parsed.hour, parsed.minute


def describe(job):
    """A short line for the job list."""
    text = f"{job.name}: daily at {job.hour:02d}:{job.minute:02d}"
    if job.timeout_minutes:
        hours, minutes = divmod(job.timeout_minutes, 60)
        parts = [f"{hours}h"] if hours else []
        if minutes:
            parts.append(f"{minutes}m")
        text += f", stops after {' '.join(parts)}"
    if job.paused:
        text += " (paused)"
    return text
