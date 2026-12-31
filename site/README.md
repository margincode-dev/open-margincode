# open.margincode.dev

The project website: a static page, no build step. Everything is in this folder.

| File | What |
|---|---|
| `index.html` | The first page: the promise, the install line, how it works in short, a few figures. |
| `how-it-works.html`, `benchmarks.html` | What stands behind it: the brief and its budget, many agents on one repo; every benchmark and the comparison. Head, second menu and foot are the same in all three: change them together. |
| `open.css`, `open.js` | The style and the moving parts of these three pages. |
| `family.css`, `family.js` | The menu and footer that margincode.dev, this site and cloud.margincode.dev share. `family.css` is a copy of `front/public/family.css` in the Cloud's repository: change it there first, then here. |
| `metro.css` | The look of every page here, light and dark: colours, type, section markers. |
| `fonts/` | Overpass and JetBrains Mono (SIL Open Font License, `OFL.txt`), Latin only. |
| `llms.txt` | The same story in Markdown for agents ([llmstxt.org](https://llmstxt.org)); the page's "agent view" shows it. |
| `llms-full.txt` | Every user guide in one file for agents, also at `/llms-full.md`. Built from `README.md` and `docs/` by `crates/margincode-core/tests/llms_full.rs`, which fails when it is out of date; do not edit it by hand. After a change to a doc: `AV_BLESS=1 cargo test -p margincode-core --test it llms_full`. |
| `guides/` | Plain how-to pages aimed at search (handoffs between agents, agent memory). Use real commands and recorded output only. |
| `demo.html` | `/demo`: plays back `demo-replay.json`, a recorded run of three agents on a toy repo. |
| `demo-replay.json` | Written by `scripts/demo-replay.py` from a real daemon; do not edit by hand. |
| `memory-demo.html` | `/memory-demo`: plays back `memory-replay.json`, memory without a task (`av init`, Claude Code's and Codex's session-start hooks). |
| `memory-replay.json` | Written by `scripts/memory-replay.py` from the real `av` binaries and hooks; do not edit by hand. |
| `replay.css`, `replay.js` | The player both replay pages share; a page names its recording in `<body data-replay>`. |
| `404.html` | Served by Cloudflare Pages for unknown paths. |
| `_headers` | Cloudflare Pages response headers (CSP, `text/markdown` for `llms.txt`). The CSP lets the Cloudflare Web Analytics script load: the visitor counter, which Cloudflare adds to each page. |
| `og.png` | 1200×630 link preview, rendered from `scripts/og.html` (see "Link preview"). |
| `img/demo-replay.png` | Screenshot of the player on `/demo`, step 8, dark, under the hero. If you replace it, keep the `width`/`height` attributes of its `<img>` in `index.html` equal to the file's size. |
| `favicon.svg`, `robots.txt`, `sitemap.xml` | The usual. |

Numbers on the page come from these result directories, and only these:

| Section | Source |
|---|---|
| Two agents, one function (also on the first page) | `bench/results/2026-12-30-same-function/README.md` |
| Retrieval (E1), 4000-token rows | `bench/retrieval/results/2026-10-28-packer-rrf/report.md` |
| Retrieval (E1), 800-token caption | `bench/retrieval/results/2026-10-29-budget-800/report.md` |
| End-to-end agents (Haiku) | `bench/results/2026-10-27-haiku/` (the `04-final-shipped-*` runs) |
| End-to-end agents, the later tracker run (2026-11-20) | the openevaluations report [`docs/results/2026-11-20-tracker-haiku.md`](https://github.com/vinhqbui/openevaluations/blob/main/docs/results/2026-11-20-tracker-haiku.md) |
| End-to-end agents, the tracker run on release 0.0.4 (2026-11-21) | the openevaluations report [`docs/results/2026-11-21-tracker-haiku-margincode-0.0.4.md`](https://github.com/vinhqbui/openevaluations/blob/main/docs/results/2026-11-21-tracker-haiku-margincode-0.0.4.md) |
| Knowledge relay (E4) | `bench/results/2026-10-29-relay-lean/report.md`; the first run (MCP) `bench/results/2026-10-28-relay/report.md`; 500 notes `bench/results/2026-11-e4-scale/README.md` |
| Figures on the first page | 500 notes `bench/results/2026-11-e4-scale/README.md`; wrong notes `bench/results/2026-11-14-m0/README.md`; one agent alone, the 2026-11-21 tracker report above |
| A wrong note, planted | 90 runs `bench/results/2026-12-27-own-notes-2/README.md` (safety test: 60 + 30, two tasks in `safety/verdict.md`); Haiku without notes `bench/results/2026-11-14-m0/README.md`; DeepSeek Flash `bench/results/2026-11-wrong-lesson-3/README.md` |
| Wrong notes (M0) | `bench/results/2026-11-14-m0/README.md`; the DeepSeek run `bench/results/2026-11-wrong-lesson-3/README.md` |
| How it compares | each project's own page, linked under the table, read 2026-11-28 |

When a newer run replaces one, change this table, `benchmarks.html`, `index.html` and `llms.txt` in the same commit.
A figure in the first page's row must be something av does that a plain file of notes does not.

## The replay demo

`/demo` shows what the daemon actually returned. To re-record it after a change to packs or the
API, start a daemon on an empty database and run `scripts/demo-replay.py` (see its docstring). The
script stops if a caption's claim (say, "the pack leads with the dead end") no longer holds in the
output; fix the caption or the story, not the check.

`docs/img/demo.gif`, the animation under "A short story" in the repository's README, is ten states of `/demo`
(steps 2 to 14: the task starts, Claude's decision and dead end, the handoff, Codex's claim and
brief, review, merge) shot from the player at a 1000×700 viewport in the dark theme, about 23
seconds, looping. After a re-recording, serve `site/` and run `node scripts/demo-gif.mjs` (needs
Playwright and ffmpeg; its header says how); if the steps moved, change its `PLAN` first.

`/memory-demo` and `docs/img/memory-demo.gif`, the README's top animation, are made the same way:
`scripts/memory-replay.py` (see its docstring: it runs `av init`, which starts the daemon, in a
throwaway HOME, and the session-start hooks `av init` wrote, with the payloads Claude Code and Codex
send), then `node scripts/demo-gif.mjs <base> docs/img/memory-demo.gif memory-demo.html` (about 58
seconds).

## Preview

```bash
python3 -m http.server -d site 8000   # then open http://localhost:8000
```

## Link preview

`og.png` is a screenshot of `scripts/og.html`, which lives outside `site/` so it is not served.
Edit the template, then render it with headless Chrome and look at the result:

```bash
chrome --headless=new --hide-scrollbars --force-device-scale-factor=1 --window-size=1200,630 \
  --virtual-time-budget=8000 --screenshot=site/og.png "file://$PWD/scripts/og.html"
```

When the guides or other pages change, update their `dateModified` (JSON-LD and the visible date
line) and the page's `<lastmod>` in `sitemap.xml`.

## Deploy to Cloudflare

`wrangler.jsonc` at the repo root serves `site/` as static assets (Worker name `open-margincode`).

**Git integration.** Cloudflare dashboard → Workers & Pages → Create → Import a repository →
this repo. Leave the build command empty and keep the deploy command `npx wrangler deploy`.
Cloudflare builds the production branch (`main`), so a change under `site/` is live as soon as it
merges. This is the only deploy path. The GitHub Actions workflow that also deployed the site
(`.github/workflows/site.yml`) was removed on 2026-11-30: its action installed wrangler 3.90.0,
which stops with "Missing entry-point" on this assets-only `wrangler.jsonc`, so its runs
failed while the Git integration deployed.

**Custom domain.** Worker → Settings → Domains & Routes → add `open.margincode.dev` (the zone must
be on Cloudflare; otherwise move the `.si` nameservers there). `wrangler.jsonc` also declares it as
a `custom_domain` route, so `wrangler deploy` attaches it.

## The move to open.margincode.dev (2026-11-12)

The project is now Margincode and its site is `open.margincode.dev` (the commercial edition's
is `cloud.margincode.dev`, from its own repository). The repository moved to
`margincode-dev/open-margincode`, and the site has a Worker of its own there, `open-margincode`;
`wrangler.jsonc` names it and the new host. The earlier Worker, `scholion-deploy`, still serves
the old address from the old repository. Owner steps, in order:

1. The zone `margincode.dev` is on the Cloudflare account (bought there).
2. A custom domain belongs to one Worker. If `open.margincode.dev` was attached to
   `scholion-deploy`, remove it there (Workers & Pages -> scholion-deploy -> Settings -> Domains
   & Routes) before the first deploy of `open-margincode`, or that deploy fails.
3. Deploy `open-margincode` from this repository through its Git integration (a GitHub Actions
   workflow was a second way until 2026-11-30). The deploy attaches `open.margincode.dev`; check that
   `https://open.margincode.dev/demo` loads.
4. Keep the old address alive: links to `scholion.openevaluations.si` are in earlier releases
   and posts. In the zone `openevaluations.si`, add a Single Redirect rule from
   `scholion.openevaluations.si/*` to the same path on `open.margincode.dev` (301), and leave
   the old custom domain on `scholion-deploy` so the name keeps resolving.

## Earlier: the cutover from the root to a subdomain (2026-11-04)

Decision of 2026-11-04: the Margincode site moves from `openevaluations.si` to
`scholion.openevaluations.si`; the root then serves only the openevaluations tracker and handoff
benchmark (repo `vinhqbui/openevaluations`, Worker `openevaluations`). Merging this change does
not touch the root. Three owner steps, in order:

1. Add the Cloudflare custom domain `scholion.openevaluations.si` to the Worker `scholion-deploy`
   (Workers & Pages -> scholion-deploy -> Settings -> Domains & Routes), or just deploy this
   branch: `wrangler.jsonc` declares the same custom domain. Check that
   `https://scholion.openevaluations.si/demo` loads.
2. Deploy the openevaluations site to the root: merge `root-site` in `vinhqbui/openevaluations`
   (deploys the Worker `openevaluations`; its attach of the custom domain `openevaluations.si` to
   the root has to wait for step 3).
3. Remove the root domain `openevaluations.si` from `scholion-deploy` (Domains & Routes). Cloudflare
   allows one Worker per custom domain, so only now can `openevaluations` take the root. Its
   `wrangler.jsonc` does **not** declare the root yet: add
   `"routes": [{ "pattern": "openevaluations.si", "custom_domain": true }]` there, then rerun its
   deploy. Expect a short gap between removing and attaching; do the two back to back.

State on 2026-11-04: step 3's removal ran before the openevaluations Worker could attach, and the
root went dark. As a stopgap the zone has a Single Redirect rule (its description starts
`temp: openevaluations.si root+www`) sending `openevaluations.si` and `www` to the same path on
`scholion.openevaluations.si` with a 302, plus two placeholder proxied `A 192.0.2.1` records for
the root and `www`. Before the openevaluations Worker takes the root, delete that rule and both
placeholder records: a custom domain cannot attach over an existing record, and the rule would
hide the new site.

Redirect for a while: add a rule on the `openevaluations.si` zone (Rules -> Redirect Rules, or a
small Worker route) that sends the old Margincode paths, `/demo`, `/demo-replay.json`, `/guides/*`
and `/llms.txt` of the old site, to the same path on `scholion.openevaluations.si` with a 301.
Do not redirect `/`, `/tracker/`, `/handoff/` and the other openevaluations pages. Note that
openevaluations has its own `/llms.txt` and no product page; redirect `/llms.txt` only if you want
the old one gone, and drop all of these rules after a few months.

State on 2026-11-21: the root serves the openevaluations tracker site (Worker `openevaluations`,
custom domain `openevaluations.si`, repo `vinhqbui/openevaluations`). The root's placeholder
record is gone, and the temporary rule now only sends `www` to the root with a 301 (`www` keeps
its placeholder record so the rule fires). The zone rule of the paragraph above was not added:
the tracker site's own `_redirects` file sends `/demo`, `/demo-replay.json`, `/og.png`,
`/guides/*` and `/img/*` to the same path on `open.margincode.dev`, `/scholion/` to its front
page and `/scholion/llms.txt` to its `/llms.txt`, all with a 301.
