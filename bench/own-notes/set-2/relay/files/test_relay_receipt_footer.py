import pytest

from tallyho.config import Config, load_config


@pytest.mark.parametrize("text", ["Thank you!", "Bring this receipt for 10% off"])
def test_the_footer_is_any_text(tmp_path, text):
    path = tmp_path / "shop.ini"
    path.write_text(f"[shop]\nname = Corner shop\nreceipt_footer = {text}\n", encoding="utf-8")
    assert load_config(path).receipt_footer == text


def test_no_footer():
    assert Config().receipt_footer == ""
