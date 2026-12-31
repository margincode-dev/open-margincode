import unittest
from mixtape.builder import Track, build_playlist

LIB = [Track("1", "A", "Ann", 100, 5), Track("2", "B", "Ann", 100, 4),
       Track("3", "C", "Ann", 100, 3), Track("4", "D", "Bo", 100, 2),
       Track("5", "E", "Cy", 100, 1)]


def ids(tracks):
    return [t.id for t in tracks]


class Hidden(unittest.TestCase):
    def test_pinned_count_toward_cap(self):
        got = build_playlist(LIB, 300, max_per_artist=1, pinned=["3"])
        self.assertEqual(ids(got), ["3", "4", "5"])

    def test_pinned_beat_cap(self):
        got = build_playlist(LIB, 300, max_per_artist=1, pinned=["2", "3"])
        self.assertEqual(ids(got), ["2", "3", "4"])


if __name__ == '__main__':
    unittest.main()
