from decimal import Decimal

from tallyho import Customer, Order
from tallyho.pricing.quote import tax_rate
from tallyho.pricing.tax import TaxTable


def order_in(region):
    return Order("o9", Customer("c9", "Ute", "ute@example.com", region))


def test_the_rate_of_the_customers_region():
    assert tax_rate(order_in("US-CA")) == Decimal("7.25")
    assert tax_rate(order_in("GB")) == Decimal(20)


def test_a_region_without_its_own_rate_pays_its_countrys():
    assert tax_rate(order_in("DE-BY")) == Decimal(19)
    assert tax_rate(order_in("GB-SCT")) == Decimal(20)


def test_elsewhere_the_default_and_a_given_table():
    assert tax_rate(order_in("FR")) == Decimal(0)
    table = TaxTable(rates={"NL": Decimal(21)}, default=Decimal(5))
    assert tax_rate(order_in("NL-NH"), table) == Decimal(21)
    assert tax_rate(order_in("BE"), table) == Decimal(5)
