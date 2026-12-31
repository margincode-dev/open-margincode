import unittest
from datetime import date, time

from rota.schedule import Shift, Volunteer, fill_rota, gaps


class RotaTest(unittest.TestCase):
    def test_shares_work(self):
        people = [Volunteer("Ana", {1, 2}), Volunteer("Ben", {1, 2})]
        shifts = [Shift("t", date(2025, 3, 4), time(9)), Shift("w", date(2025, 3, 5), time(9))]
        self.assertEqual(fill_rota(shifts, people), {"t": "Ana", "w": "Ben"})

    def test_gap_when_nobody_trained(self):
        people = [Volunteer("Ana", {1})]
        rota = fill_rota([Shift("v", date(2025, 3, 4), time(9), "van")], people)
        self.assertEqual(gaps(rota), ["v"])
