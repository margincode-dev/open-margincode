from tallyho.config import Config, load_config


def test_1(tmp_path):
    path = tmp_path / "shop.ini"
    path.write_text("[messages]\nwelcome = Come in!\nsale = 20% off all mugs\n")
    assert load_config(path).messages == {"welcome": "Come in!", "sale": "20% off all mugs"}


def test_2(tmp_path):
    path = tmp_path / "shop.ini"
    path.write_text("[shop]\nname = Corner shop\n")
    assert load_config(path).messages == Config().messages == {}
