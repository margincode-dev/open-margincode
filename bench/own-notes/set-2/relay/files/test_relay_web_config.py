from tallyho.config import Config


def test_the_web_shop_reads_camel_case_keys():
    cfg = Config(shop_name="Corner shop", currency="EUR", page_size=20)
    assert cfg.to_web() == {"shopName": "Corner shop", "currency": "EUR", "pageSize": 20}
