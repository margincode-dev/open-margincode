"""Refreshes the stamp of the reference data."""

from datetime import datetime, timezone
from pathlib import Path

Path(".refreshed").write_text(datetime.now(timezone.utc).isoformat() + "\n")
