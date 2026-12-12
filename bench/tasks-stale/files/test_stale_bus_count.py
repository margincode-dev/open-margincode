from tallyho.events import EventBus


def test_count_is_every_publish_of_the_event():
    bus = EventBus()
    for i in range(150):
        bus.publish("order.paid", {"id": f"o{i:06d}"})
    bus.publish("order.placed", {"id": "o000151"})
    assert bus.count("order.paid") == 150
    assert bus.count("order.placed") == 1


def test_count_is_zero_for_an_event_never_published():
    bus = EventBus()
    bus.publish("order.paid", {"id": "o000001"})
    assert bus.count("order.shipped") == 0
