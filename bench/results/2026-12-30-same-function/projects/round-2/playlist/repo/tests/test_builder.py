import unittest

from mixtape.builder import Track, build_playlist, format_duration


class BuildPlaylistTest(unittest.TestCase):
    def test_best_that_fit(self):
        lib = [Track("1", "Long", "Ann", 500, 5), Track("2", "Short", "Bo", 100, 2)]
        self.assertEqual(build_playlist(lib, 200), [lib[1]])

    def test_duration(self):
        self.assertEqual(format_duration(125), "2:05")
