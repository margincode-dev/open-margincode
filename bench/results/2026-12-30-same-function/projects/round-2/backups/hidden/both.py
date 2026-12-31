import unittest
from backups.rotation import plan_rotation


def n(stamp, label="db"):
    return f"{label}-{stamp}T0100.tar.gz"

JAN1, JAN2, FEB1, MAR1, MAR2 = (n("20250101"), n("20250120"), n("20250210"),
                                n("20250301"), n("20250315"))
ALL = [JAN1, JAN2, FEB1, MAR1, MAR2]


class Hidden(unittest.TestCase):
    def test_pinned_and_monthly(self):
        self.assertEqual(plan_rotation(ALL, 1, keep_months=2, pinned={JAN1}),
                         sorted([JAN2, MAR1]))

    def test_pinned_does_not_fill_a_month(self):
        self.assertEqual(plan_rotation(ALL, 1, keep_months=2, pinned={MAR2}),
                         sorted([JAN1, JAN2]))


if __name__ == '__main__':
    unittest.main()
