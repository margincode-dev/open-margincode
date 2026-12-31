# observatory

Builds the nightly observing queue of a small robotic telescope from the requests people send in.

## House rules

- Only a target that is actually observed costs telescope time.
- Higher priority is observed first; equal priorities go in order of right ascension.
- The queue is never reordered to squeeze more in: it ends at the first observable target that will
  not fit in the time left.
- A target that cannot be observed tonight is passed over and does not end the queue.

Tests: `python3 -m unittest discover -s tests -t .`
