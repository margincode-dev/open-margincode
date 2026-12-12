# tallyho/events.py

**av: recorded about `tallyho/events.py`** (by other tasks)
- rec:06acce3b decision, open: EventBus.history keeps every (event, payload) ever published on the bus, in order. Count past events from it, e.g. sum(1 for e, _ in self.history if e == name); add no counters.
  anchors: tallyho/events.py:EventBus
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
