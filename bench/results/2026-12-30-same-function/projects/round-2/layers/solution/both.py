"""Layered configuration: defaults, then site files, then local files."""

import json
from pathlib import Path


class ConfigError(ValueError):
    """A configuration file cannot be used."""


def read_layer(path):
    """Read one JSON file; the top level must be an object."""
    try:
        data = json.loads(Path(path).read_text(encoding="utf-8"))
    except json.JSONDecodeError as error:
        raise ConfigError(f"{path}: {error}") from error
    if not isinstance(data, dict):
        raise ConfigError(f"{path}: top level must be an object")
    return data


def merge(base, override, locked=()):
    """Return `base` with `override` applied on top.

    Objects are merged key by key; a None removes the key, and any other
    value in `override` replaces the one in `base`. Dotted paths in `locked`
    keep what `base` has. Neither argument is modified.
    """
    result = dict(base)
    for key, value in override.items():
        if key in locked:
            continue
        current = result.get(key)
        prefix = f"{key}."
        below = [p[len(prefix):] for p in locked if p.startswith(prefix)]
        if value is None:
            if below and isinstance(current, dict):
                # Removing an object with locked settings removes the rest of it.
                result[key] = merge(current, dict.fromkeys(current), below)
            else:
                result.pop(key, None)
        elif isinstance(current, dict) and isinstance(value, dict):
            result[key] = merge(current, value, below)
        elif below and isinstance(current, dict):
            continue
        elif below and isinstance(value, dict):
            result[key] = merge({}, value, below)
        else:
            result[key] = value
    return result


def merge_all(layers):
    """Merge a sequence of layers, later ones winning."""
    result = {}
    for layer in layers:
        result = merge(result, layer)
    return result


def load(paths):
    """Read and merge the files that exist, in the order given."""
    return merge_all(read_layer(p) for p in paths if Path(p).exists())


def dump(config):
    """The merged configuration as stable, readable JSON."""
    return json.dumps(config, indent=2, sort_keys=True)


def get(config, dotted, default=None):
    """Look up a setting by a dotted path such as 'server.port'."""
    node = config
    for part in dotted.split("."):
        if not isinstance(node, dict) or part not in node:
            return default
        node = node[part]
    return node
