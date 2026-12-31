import unittest
from timetable.board import Service, journey_minutes, next_departures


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


class BoardTest(unittest.TestCase):
    def test_from_noon(self):
        self.assertEqual(numbers("11:00", limit=2), ["A3", "A4"])

    def test_over_midnight(self):
        self.assertEqual(journey_minutes('23:30', '00:15'), 45)


if __name__ == '__main__':
    unittest.main()
