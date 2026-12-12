from tallyho.money import Money
from tallyho.pricing.tax import default_tax_table


def test_tax_included_is_the_tax_inside_a_gross_price():
    taxes = default_tax_table()
    assert taxes.tax_included(Money.of("107.25"), "US-CA") == Money.of("7.25")
    assert taxes.tax_included(Money.of("120.00"), "GB") == Money.of("20.00")
    assert taxes.tax_included(Money.of("11.90"), "DE") == Money.of("1.90")


def test_tax_included_is_zero_where_there_is_no_tax():
    assert default_tax_table().tax_included(Money.of("10.00"), "US-OR") == Money.zero()
