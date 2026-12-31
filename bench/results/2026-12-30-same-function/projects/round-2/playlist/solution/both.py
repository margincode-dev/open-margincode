"""Build playlists from a personal music library."""

from dataclasses import dataclass


@dataclass(frozen=True)
class Track:
    """One song in the library."""

    id: str
    title: str
    artist: str
    seconds: int
    rating: int = 3


def total_seconds(tracks):
    """Running time of a list of tracks."""
    return sum(track.seconds for track in tracks)


def by_preference(tracks):
    """Best rated first, then by title."""
    return sorted(tracks, key=lambda t: (-t.rating, t.title))


def build_playlist(library, max_seconds, max_per_artist=None, pinned=()):
    """Pick the best rated tracks that fit in `max_seconds`.

    Tracks are considered in order of preference; one that does not fit is
    skipped and shorter ones further down may still be taken.
    """
    by_id = {track.id: track for track in library}
    playlist = [by_id[track_id] for track_id in pinned]
    used = total_seconds(playlist)
    per_artist = {}
    for track in playlist:
        per_artist[track.artist] = per_artist.get(track.artist, 0) + 1
    for track in by_preference(library):
        if track.id in pinned:
            continue
        if used + track.seconds > max_seconds:
            continue
        count = per_artist.get(track.artist, 0)
        if max_per_artist is not None and count >= max_per_artist:
            continue
        playlist.append(track)
        used += track.seconds
        per_artist[track.artist] = count + 1
    return playlist


def format_duration(seconds):
    """Render seconds as minutes and seconds, e.g. 125 -> '2:05'."""
    minutes, rest = divmod(seconds, 60)
    return f"{minutes}:{rest:02d}"


def artists(tracks):
    """Distinct artists, in order of first appearance."""
    return list(dict.fromkeys(track.artist for track in tracks))


def find_by_artist(library, artist):
    """All tracks by one artist, ignoring case."""
    wanted = artist.casefold()
    return [track for track in library if track.artist.casefold() == wanted]


def describe(playlist):
    """A printable track listing with the running time."""
    lines = [f"{i}. {t.artist} - {t.title}" for i, t in enumerate(playlist, 1)]
    lines.append(f"Total {format_duration(total_seconds(playlist))}")
    return "\n".join(lines)
