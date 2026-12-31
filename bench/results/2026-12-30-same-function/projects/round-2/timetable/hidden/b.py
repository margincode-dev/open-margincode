import unittest
from timetable.board import Service, next_departures


WEEKEND = frozenset({5, 6})
TRAINS = [
    Service("A1", "Elm", "06:00", "Port", frozenset(range(5))),
    Service("A2", "Elm", "07:00", "Port", WEEKEND),
    Service("A3", "Elm", "12:00", "Port"),
    Service("A4", "Elm", "22:00", "Port", frozenset(range(5))),
    Service("A5", "Elm", "23:00", "Port", WEEKEND),
]


def numbers(*args, **kwargs):
    return [s.number for s in next_departures(TRAINS, "Elm", *args, **kwargs)]


class Hidden(unittest.TestCase):
    def test_wraps(self):
        self.assertEqual(numbers("22:30"), ["A5", "A1", "A2"])

    def test_each_once(self):
        self.assertEqual(numbers("12:30", limit=9), ["A4", "A5", "A1", "A2", "A3"])

if __name__ == '__main__':
    unittest.main()
