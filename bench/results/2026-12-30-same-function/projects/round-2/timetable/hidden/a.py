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
    def test_weekday(self):
        self.assertEqual(numbers("00:00", limit=3, day=0), ["A1", "A3", "A4"])

    def test_weekend(self):
        self.assertEqual(numbers("08:00", limit=2, day=6), ["A3", "A5"])

    def test_none_that_day(self):
        only = [Service('B', 'Oak', '09:00', 'Port', WEEKEND)]
        self.assertEqual(next_departures(only, 'Oak', '00:00', day=1), [])


if __name__ == '__main__':
    unittest.main()
