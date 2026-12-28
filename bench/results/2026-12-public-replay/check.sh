# The one check command of the public replay (PREREG.md, "Check"). `replay --check` runs it with
# `sh -c` in the session's working copy, so it picks the repository by a file each task's parent
# has. Not yet verified to pass on any parent commit: the parent gate (README.md, step 3) does.
# Installs (crates, npm and pnpm packages) go under $HOME, the session's own home with
# --agent-user, so they need the network.
set -eu
if [ -f src/click/core.py ]; then
  export PYTHONPATH=src
  exec /srv/pubvenv/bin/python -m pytest -x -q -p no:cacheprovider tests
elif [ -f crates/printer/Cargo.toml ]; then
  export CARGO_HOME="$HOME/.cargo"
  exec cargo test --workspace --locked -q
elif [ -f src/walk.rs ]; then
  export CARGO_HOME="$HOME/.cargo"
  exec cargo test --locked -q
elif [ -f source/core/Ky.ts ]; then
  npm install --ignore-scripts --no-audit --no-fund --no-package-lock
  npx tsc --project tsconfig.test.json
  exec npx ava
elif [ -f src/hono.ts ]; then
  export COREPACK_ENABLE_DOWNLOAD_PROMPT=0
  corepack pnpm install --frozen-lockfile --ignore-scripts
  corepack pnpm exec tsc -p tsconfig.spec.json
  corepack pnpm exec vp test --run --project main
  exec corepack pnpm -r --filter './adapters/*' run test
fi
echo "public-replay check: no known repository here" >&2
exit 1
