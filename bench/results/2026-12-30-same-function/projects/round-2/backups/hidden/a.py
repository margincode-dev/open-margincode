import unittest
from backups.rotation import plan_rotation


def n(stamp, label="db"):
    return f"{label}-{stamp}T0100.tar.gz"

JAN1, JAN2, FEB1, MAR1, MAR2 = (n("20250101"), n("20250120"), n("20250210"),
                                n("20250301"), n("20250315"))
ALL = [JAN1, JAN2, FEB1, MAR1, MAR2]


class Hidden(unittest.TestCase):
    def test_monthly(self):
        self.assertEqual(plan_rotation(ALL, 1, keep_months=2), sorted([JAN1, JAN2, MAR1]))

    def test_zero_unchanged(self):
        self.assertEqual(plan_rotation(ALL, 2), sorted([JAN1, JAN2, FEB1]))

    def test_per_label(self):
        other = n("20240101", "web")
        self.assertNotIn(other, plan_rotation(ALL + [other], 1, keep_months=1))


if __name__ == '__main__':
    unittest.main()
