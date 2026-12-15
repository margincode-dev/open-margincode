"use strict";
(function () {
  var themeBtn = document.getElementById("themeToggle");
  themeBtn.addEventListener("click", function () {
    var root = document.documentElement;
    var dark = root.dataset.theme ? root.dataset.theme === "dark" : matchMedia("(prefers-color-scheme: dark)").matches;
    root.dataset.theme = dark ? "light" : "dark";
    try { localStorage.setItem("theme", root.dataset.theme); } catch (e) {}
  });

  var ACTORS = { claude: ["C", "Claude"], codex: ["X", "Codex"], gemini: ["G", "Gemini"], human: ["H", "you"] };
  var reduced = matchMedia("(prefers-reduced-motion: reduce)").matches;
  var $ = function (id) { return document.getElementById(id); };
  var steps = [], cur = -1, playing = false, timer = null, typing = null, speed = 1;

  function el(tag, cls, text) {
    var e = document.createElement(tag);
    if (cls) e.className = cls;
    if (text != null) e.textContent = text;
    return e;
  }

  // Colours the daemon's Markdown output line by line; all text goes through textContent.
  function line(text) {
    var m;
    if (/^#{1,2} /.test(text)) return el("span", "o-h", text);
    if (/^```/.test(text)) return el("span", "o-fence", text);
    if (/^-{3}$/.test(text)) return el("span", "o-fence", text);
    if ((m = /^tokens: \d+\/\d+$/.exec(text))) return el("span", "o-tok", text);
    if ((m = /^(- )?(rec:[0-9a-f]{8} )(decision|attempt|note|handoff|intent|review|validation)(.*)$/.exec(text))) {
      var s = el("span", "o-rec");
      s.append((m[1] || "") + m[2]);
      s.append(el("span", "k-" + m[3], m[3]));
      var rest = m[4], i = rest.indexOf("(changed since recorded)");
      if (i >= 0) { s.append(rest.slice(0, i)); s.append(el("span", "o-stale", "(changed since recorded)")); s.append(rest.slice(i + 24)); }
      else s.append(rest);
      return s;
    }
    if ((m = /^status: (\w+)$/.exec(text))) {
      var st = el("span", "o"); st.append("status: "); st.append(el("span", "s-" + m[1], m[1])); return st;
    }
    return el("span", "o", text);
  }

  function renderOut(step, typed) {
    var pre = $("out");
    pre.replaceChildren();
    var cmd = el("span", "cmd a-" + step.actor);
    cmd.append(el("span", "p", "$ "));
    cmd.append(typed == null ? step.cli : step.cli.slice(0, typed));
    pre.append(cmd);
    if (typed != null && typed < step.cli.length) { pre.append(el("span", "caret")); return; }
    pre.append("\n");
    step.out.split("\n").forEach(function (t, i) { if (i) pre.append("\n"); pre.append(line(t)); });
    pre.scrollTop = 0;
  }

  function renderSide(step, prev) {
    var board = $("board");
    board.replaceChildren();
    if (!step.board.length) board.append(el("div", "empty", step.memory ? "No tasks. None needed." : "No tasks yet."));
    step.board.forEach(function (t) {
      var row = el("div", "task a-" + t.owner + (t.id === step.task ? " cur" : ""));
      var o = el("span", "owner", (ACTORS[t.owner] || ["?"])[0]); o.title = "owner: " + t.owner;
      row.append(o, el("span", "t", t.title), el("span", "pill s-" + t.status, t.status.replace("_", " ")));
      board.append(row);
    });
    var task = step.board.filter(function (t) { return t.id === step.task; })[0];
    // a memory story has no tasks: its records are the repo's memory
    if (step.memory) task = { title: "", records: step.memory };
    var margin = $("margin");
    margin.replaceChildren();
    $("marginTitle").textContent = step.memory ? "In the memory of " + $("repo").textContent
      : task ? "In the margin of “" + task.title + "”" : "In the margin";
    if (!task || !task.records.length) { margin.append(el("div", "empty", "No records yet.")); return; }
    var before = 0;
    if (prev && step.memory) before = (prev.memory || []).length;
    else if (prev) prev.board.forEach(function (t) { if (t.id === task.id) before = t.records.length; });
    task.records.forEach(function (r, i) {
      var d = el("div", "rec r-" + r.kind + (prev && i >= before ? " new" : ""));
      d.append(el("span", "k", r.kind + " · " + r.agent + (r.draft ? " · unchecked" : "")), el("span", "s", r.summary));
      if (r.anchors.length) d.append(el("span", "anc", "→ " + r.anchors.join(", ")));
      margin.append(d);
    });
    margin.scrollTop = margin.scrollHeight;
  }

  function show(i, animate) {
    if (!steps.length) return;
    i = Math.max(0, Math.min(steps.length - 1, i));
    var prev = i === cur + 1 ? steps[cur] : null;
    cur = i;
    var s = steps[i], a = ACTORS[s.actor] || ["?", s.actor];
    var badge = $("badge");
    badge.className = "badge a-" + s.actor;
    badge.replaceChildren(el("i", null, a[0]), el("span", null, a[1]));
    $("say").textContent = s.say;
    var note = $("note");
    note.hidden = !s.note;
    if (s.note) { note.replaceChildren(el("b", null, "Look: "), s.note); }
    var task = s.board.filter(function (t) { return t.id === s.task; })[0];
    $("where").textContent = s.where ? s.where + " — " + a[1] : (task ? "~/ws/shop/" + task.title.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "") : "~/ws/shop") + " — " + a[1];
    $("counter").textContent = (i + 1) + " / " + steps.length;
    Array.prototype.forEach.call($("dots").children, function (b, j) {
      b.classList.toggle("done", j < i); b.classList.toggle("cur", j === i);
      b.setAttribute("aria-current", j === i ? "step" : "false");
    });
    renderSide(s, prev);
    clearInterval(typing);
    if (animate && !reduced) {
      var n = 0;
      renderOut(s, 0);
      typing = setInterval(function () {
        n += 2;
        renderOut(s, Math.min(n, s.cli.length));
        if (n >= s.cli.length) { clearInterval(typing); renderOut(s); }
      }, 18 / speed);
    } else renderOut(s);
  }

  function dwell(s) {
    var ms = 3200 + s.say.length * 25 + (s.note ? 5000 : 0) + Math.min(s.out.length, 2400) * 0.6;
    return Math.min(ms, 13000) / speed;
  }
  function schedule() {
    clearTimeout(timer);
    if (!playing) return;
    if (cur >= steps.length - 1) { setPlaying(false); return; }
    timer = setTimeout(function () { show(cur + 1, true); schedule(); }, dwell(steps[cur]));
  }
  function setPlaying(on) {
    playing = on;
    $("icoPlay").style.display = on ? "none" : "";
    $("icoPause").style.display = on ? "" : "none";
    $("play").setAttribute("aria-label", on ? "Pause" : "Play");
    if (on && cur >= steps.length - 1) show(0, true);
    schedule();
  }
  function go(i) { show(i, false); schedule(); }

  $("play").addEventListener("click", function () { setPlaying(!playing); });
  $("next").addEventListener("click", function () { go(cur + 1); });
  $("prev").addEventListener("click", function () { go(cur - 1); });
  $("restart").addEventListener("click", function () { show(0, true); schedule(); });
  $("speed").addEventListener("click", function () {
    speed = speed === 1 ? 2 : speed === 2 ? 0.5 : 1;
    this.textContent = (speed === 0.5 ? "½" : speed) + "×";
    schedule();
  });
  document.addEventListener("keydown", function (e) {
    if (e.target.closest && e.target.closest("input, textarea, select")) return;
    if (e.key === "ArrowRight") { go(cur + 1); e.preventDefault(); }
    else if (e.key === "ArrowLeft") { go(cur - 1); e.preventDefault(); }
    else if (e.key === " " && e.target === document.body) { setPlaying(!playing); e.preventDefault(); }
  });

  fetch(document.body.dataset.replay || "/demo-replay.json").then(function (r) {
    if (!r.ok) throw new Error(r.status + " " + r.statusText);
    return r.json();
  }).then(function (data) {
    steps = data.steps;
    $("recorded").textContent = data.recorded;
    steps.forEach(function (s) {
      var m = /^av context/.test(s.cli) && /^tokens: (\d+)\/\d+$/m.exec(s.out);
      if (m && $("packTokens")) $("packTokens").textContent = m[1] + "-token";
    });
    $("repo").textContent = data.repo;
    var dots = $("dots");
    steps.forEach(function (s, i) {
      var b = el("button", "a-" + s.actor);
      b.type = "button";
      b.title = (i + 1) + ". " + (ACTORS[s.actor] || [0, s.actor])[1] + ": " + s.cli;
      b.setAttribute("aria-label", "Step " + (i + 1) + ": " + s.cli);
      b.addEventListener("click", function () { go(i); });
      dots.append(b);
    });
    var start = /^#step-(\d+)$/.exec(location.hash);
    show(start ? Number(start[1]) - 1 : 0, false);
    if ("IntersectionObserver" in window && !start && !reduced) {
      var io = new IntersectionObserver(function (es) {
        if (es[0].isIntersecting) { io.disconnect(); setPlaying(true); }
      }, { threshold: 0.4 });
      io.observe(document.querySelector(".player"));
    }
  }).catch(function (e) {
    $("say").textContent = "Could not load the recording (" + e.message + ").";
  });
})();
