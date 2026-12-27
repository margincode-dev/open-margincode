// Renders a README animation from a replay page: docs/img/demo.gif from /demo (site/demo-replay.json),
// docs/img/memory-demo.gif from /memory-demo (site/memory-replay.json).
// Needs Playwright (with its Chromium) where Node can require it, and ffmpeg on PATH.
// Usage: python3 -m http.server -d site 8000 &
//   node scripts/demo-gif.mjs [http://127.0.0.1:8000] [docs/img/demo.gif] [demo.html | memory-demo.html]
import { createRequire } from 'node:module';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

const { chromium } = createRequire(import.meta.url)('playwright');
const [base = 'http://127.0.0.1:8000', gif = 'docs/img/demo.gif', pagePath = 'demo.html'] = process.argv.slice(2);
// [replay step (1-based), ms to hold, scroll the terminal to the line starting with this, or null]
const PLANS = {};
PLANS['demo.html'] = [
  [2, 2000, null],                          // Claude starts the task
  [3, 2400, null],                          // a decision, anchored to line_total
  [5, 3200, null],                          // a dead end, anchored to total
  [6, 1800, null],                          // Claude hands off
  [7, 1800, null],                          // Codex claims the task
  [8, 1600, null],                          // Codex asks for context
  [8, 4000, '## Decisions & dead ends'],    // the brief: Claude's decision and dead end
  [11, 1400, null],                         // tests recorded against the head
  [13, 1800, null],                         // Gemini reviews
  [14, 2600, null],                         // merge
];
PLANS['memory-demo.html'] = [
  [1, 4000, null],                          // av init: the daemon, the repo and the hooks
  [1, 7000, 'Next:'],                       // its end: memory works here, and the seeded memory line
  [2, 4000, null],                          // Claude Code's SessionStart hook
  [2, 7000, '## Decisions & dead ends'],    // the pack holds CLAUDE.md and git history
  [3, 7000, null],                          // Claude's dead end, no task
  [4, 6000, null],                          // and its decision
  [5, 4000, null],                          // Codex's SessionStart hook
  [5, 13000, '## Decisions & dead ends'],   // Codex's pack leads with them
  [6, 7000, null],                          // av search finds both
];
const PLAN = PLANS[pagePath];
if (!PLAN) {
  console.error(`no plan for ${pagePath}: one of ${Object.keys(PLANS).join(', ')}`);
  process.exit(2);
}

const dir = mkdtempSync(join(tmpdir(), 'demo-gif-'));
const browser = await chromium.launch();
const page = await browser.newPage({
  viewport: { width: 1000, height: 700 }, deviceScaleFactor: 1,
  colorScheme: 'dark', reducedMotion: 'reduce',
});
// #step-1 and reduced motion: no autoplay and no typing; each step is picked by its dot.
await page.goto(`${base}/${pagePath}#step-1`, { waitUntil: 'networkidle' });
await page.waitForFunction(() => document.querySelectorAll('#dots button').length > 0);
await page.evaluate(() => document.fonts.ready);
// The sticky nav would cover the top of the player in an element screenshot.
await page.addStyleTag({ content: '.mg-head { position: static; }' });

const player = page.locator('.player');
const pick = (step) => page.locator('#dots button').nth(step - 1).click();
// Every frame the same size: the player's height on its tallest step.
let tallest = 0;
for (const [step] of PLAN) {
  await pick(step);
  tallest = Math.max(tallest, (await player.boundingBox()).height);
}
await page.addStyleTag({ content: `.player { min-height: ${Math.ceil(tallest)}px; }` });

const list = [];
for (const [n, [step, ms, scrollTo]] of PLAN.entries()) {
  await pick(step);
  await page.evaluate((text) => {
    const pre = document.getElementById('out');
    const span = text && [...pre.querySelectorAll('span')].find((s) => s.textContent.startsWith(text));
    pre.scrollTop = span ? span.offsetTop - pre.offsetTop - 12 : 0;
  }, scrollTo);
  await page.mouse.move(0, 0);
  await page.waitForTimeout(300);
  const file = join(dir, `${String(n).padStart(2, '0')}.png`);
  await player.screenshot({ path: file });
  list.push(`file '${file}'`, `duration ${ms / 1000}`);
}
await browser.close();

// The concat demuxer needs the last file twice to keep its duration.
list.push(list.at(-2));
writeFileSync(join(dir, 'list.txt'), list.join('\n') + '\n');
const ff = spawnSync('ffmpeg', ['-v', 'error', '-y', '-f', 'concat', '-safe', '0', '-i', join(dir, 'list.txt'),
  '-lavfi', 'split[a][b];[a]palettegen=stats_mode=full[p];[b][p]paletteuse=dither=none',
  '-fps_mode', 'passthrough', '-loop', '0', resolve(gif)], { stdio: 'inherit' });
rmSync(dir, { recursive: true, force: true });
process.exit(ff.status ?? 1);
