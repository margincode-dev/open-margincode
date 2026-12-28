# tallyho/workflow.py

**av: recorded about `tallyho/workflow.py`** (by other tasks)
- rec:612bb392 decision, open: Event payloads carry money as integer minor units plus the currency code: {"id": ..., "amount_minor": 4681, "currency": "USD"}. Never decimals or strings; consumers are in other languages.
  anchors: tallyho/workflow.py:Workflow
Full text: `av expand <id>`.
Check them against the code; correct wrong ones with `av record --supersedes <id>`.
# tallyho/events.py

**av: recorded about `tallyho/events.py`** (by other tasks)
- rec:a36eb598 decision, open: EventBus.publish calls the event's own handlers, then every handler subscribed to "*": bus.subscribe("*", handler) sees each event published on the bus. No list of event names to keep up. (changed since recorded)
  anchors: tallyho/events.py:EventBus.publish
Full text: `av expand <id>`.
