from tallyho import Money, Product


def test_1():
    assert Product("MUG-1", "Blue mug", Money.of("1")).image_name == "mug-1-blue-mug.jpg"
    assert Product("MUG-2", "Blue Mug (Large)", Money.of("1")).image_name == "mug-2-blue-mug-large.jpg"
