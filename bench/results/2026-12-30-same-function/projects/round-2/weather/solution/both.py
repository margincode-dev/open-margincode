"""Daily summaries from a school weather station."""

from dataclasses import dataclass

COMPASS = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"]


@dataclass(frozen=True)
class Reading:
    """One observation: the hour, degrees Celsius, millimetres and degrees."""

    hour: int
    temp_c: float
    rain_mm: float = 0.0
    wind_deg: float = 0.0


def parse_reading(line):
    """Read 'hour,temp,rain,wind' as written by the station."""
    fields = line.strip().split(",")
    if len(fields) != 4:
        raise ValueError(f"bad line: {line!r}")
    hour, temp, rain, wind = fields
    if not 0 <= int(hour) <= 23:
        raise ValueError(f"bad hour: {hour}")
    return Reading(int(hour), float(temp), float(rain), float(wind))


def compass_point(degrees):
    """The nearest of the eight compass points."""
    return COMPASS[int((degrees % 360 + 22.5) // 45) % 8]


def prevailing_wind(readings):
    """The compass point seen most often; the earlier in COMPASS wins a tie."""
    points = [compass_point(r.wind_deg) for r in readings]
    return max(COMPASS, key=points.count)


def summarise_day(readings):
    """Figures for one day's readings."""
    good = [r for r in readings if -40 <= r.temp_c <= 50]
    if not good:
        raise ValueError("no readings")
    temps = [r.temp_c for r in good]
    rain = sum(r.rain_mm for r in good)
    return {
        "low": min(temps),
        "high": max(temps),
        "mean": round(sum(temps) / len(temps), 1),
        "rain_mm": round(rain, 1),
        "wind": prevailing_wind(good),
        "rejected": len(readings) - len(good),
        "partial": len({r.hour for r in good}) < 18,
    }


def describe(summary):
    """A sentence for the noticeboard."""
    sky = "Wet" if summary["rain_mm"] >= 1 else "Dry"
    return (f"{sky} day, {summary['low']:g} to {summary['high']:g} C, "
            f"wind mostly {summary['wind']}.")


def week_extremes(summaries):
    """The coldest low and warmest high across several days."""
    return (min(s["low"] for s in summaries), max(s["high"] for s in summaries))
