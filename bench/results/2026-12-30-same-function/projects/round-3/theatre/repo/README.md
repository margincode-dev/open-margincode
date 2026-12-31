# boxoffice

Picks and sells seats for a small theatre. A row is a string: `.` is free, `x` is sold.

## House rules

- What a customer needs (such as step-free access) is a hard limit: never offer a seat that breaks it,
  even if that means offering nothing.
- What the theatre merely prefers (such as not leaving lone seats) never turns a sale away: it only
  chooses among the seats that meet the customer's needs.
- Seat numbers start at 1. Rows are listed front to back.

Tests: `python3 -m unittest discover -s tests -t .`
