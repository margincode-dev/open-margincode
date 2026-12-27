// What moves on the open source site's own pages; each part runs only where its elements are.
(function () {
  var reduce = window.matchMedia('(prefers-reduced-motion: reduce)').matches;

  // reveal on scroll
  var els = document.querySelectorAll('.reveal');
  if ('IntersectionObserver' in window && !reduce) {
    var io = new IntersectionObserver(function (entries) {
      entries.forEach(function (e) { if (e.isIntersecting) { e.target.classList.add('in'); io.unobserve(e.target); } });
    }, { rootMargin: '0px 0px -8% 0px' });
    els.forEach(function (el) { io.observe(el); });
  } else {
    els.forEach(function (el) { el.classList.add('in'); });
  }

  // copy buttons
  var copyIcon = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><rect x="9" y="9" width="13" height="13" rx="2"/><path d="M5 15H4a2 2 0 01-2-2V4a2 2 0 012-2h9a2 2 0 012 2v1"/></svg>';
  var okIcon = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" aria-hidden="true"><path d="M20 6L9 17l-5-5"/></svg>';
  document.querySelectorAll('.copy').forEach(function (b) {
    b.innerHTML = copyIcon;
    b.addEventListener('click', function () {
      var text = b.parentNode.querySelector('code').innerText.replace(/\\\n\s*/g, '');
      var done = function () { b.innerHTML = okIcon; b.classList.add('done'); setTimeout(function () { b.innerHTML = copyIcon; b.classList.remove('done'); }, 1400); };
      if (navigator.clipboard) navigator.clipboard.writeText(text).then(done, function () {});
    });
  });

  if (document.getElementById('agentToggle')) {
    // agent view: the page as an agent reads it
    var toggle = document.getElementById('agentToggle');
    var view = document.getElementById('agentView');
    var pre = document.getElementById('agentText');
    var loaded = false;
    toggle.addEventListener('click', function () {
      var on = toggle.getAttribute('aria-pressed') !== 'true';
      toggle.setAttribute('aria-pressed', String(on));
      view.style.setProperty('--top', toggle.closest('.sub').getBoundingClientRect().bottom + 'px');
      view.classList.toggle('on', on);
      view.setAttribute('aria-hidden', String(!on));
      document.body.style.overflow = on ? 'hidden' : '';
      if (on && !loaded) {
        fetch('/llms.txt').then(function (r) { if (!r.ok) throw 0; return r.text(); })
          .then(function (t) { pre.textContent = t; loaded = true; })
          .catch(function () { pre.textContent = 'Could not load /llms.txt here. It is served next to this page on open.margincode.dev.'; });
      }
    });
  }

  if (document.getElementById('t1')) {
    // two agents, one task: handoff and claim
    var t1 = [
      ['$ av handoff --done "retry loop + Retry-After"', ''],
      ['    --remaining "tests for the 429 path"', ''],
      ['handoff rec:9d02e6b1 · task add-retry → handed_off', 'ok'],
      ['bundle: goal · 3 records · 1 change · 1 open question', 'dim'],
      ['', ''],
      ['$ av record --kind note --summary "late write"', ''],
      ['error: claim lost: codex claimed task add-retry', 'warn'],
      ['(generation 2, this write was made under 1)', 'warn']
    ];
    var t2 = [
      ['$ AV_AGENT=codex av claim add-retry', ''],
      ['claimed add-retry · generation 2 · lease 30m', 'ok'],
      ['', ''],
      ['## Handoff', 'h'],
      ['done: retry loop + Retry-After', ''],
      ['remaining: tests for the 429 path', ''],
      ['dead end: tenacity (not installed)', 'warn'],
      ['changes: shared/text.py (+9 −2)', 'dim'],
      ['$ av context', '']
    ];
    function render(el, lines, n) {
      el.innerHTML = '';
      lines.slice(0, n).forEach(function (l) {
        var s = document.createElement('span');
        s.className = 'line' + (l[1] ? ' ' + l[1] : '');
        s.textContent = l[0] || ' ';
        el.appendChild(s);
      });
    }
    function play(el, lines, delay) {
      if (reduce) { render(el, lines, lines.length); return; }
      var i = 0, c = 0, cur;
      el.innerHTML = '';
      function tick() {
        if (i >= lines.length) {
          var k = document.createElement('span'); k.className = 'cursor'; el.appendChild(k);
          setTimeout(function () { play(el, lines, 0); }, 6000);
          return;
        }
        var l = lines[i];
        if (c === 0) { cur = document.createElement('span'); cur.className = 'line' + (l[1] ? ' ' + l[1] : ''); el.appendChild(cur); }
        var typing = l[0].charAt(0) === '$' || l[0].charAt(0) === ' ';
        if (typing && c < l[0].length) { c++; cur.textContent = l[0].slice(0, c); setTimeout(tick, 18); return; }
        cur.textContent = l[0] || ' ';
        i++; c = 0;
        setTimeout(tick, typing ? 260 : 140);
      }
      setTimeout(tick, delay);
    }
    var a = document.getElementById('t1'), b = document.getElementById('t2');
    render(a, t1, t1.length); render(b, t2, t2.length);
    // typing starts from nothing: keep the full height, so the page below does not move
    [a, b].forEach(function (el) { el.style.minHeight = el.offsetHeight + 'px'; });
    if ('IntersectionObserver' in window) {
      var seen = false;
      new IntersectionObserver(function (e, o) {
        if (e[0].isIntersecting && !seen) { seen = true; o.disconnect(); play(a, t1, 0); play(b, t2, 1800); }
      }, { threshold: .4 }).observe(a);
    }
  }

  // ---------- scroll progress ----------
  var bar = document.getElementById('progress');
  function onScroll() {
    var h = document.documentElement.scrollHeight - innerHeight;
    bar.style.transform = 'scaleX(' + (h > 0 ? Math.min(1, scrollY / h) : 0) + ')';
  }
  addEventListener('scroll', onScroll, { passive: true }); onScroll();

  if (document.getElementById('ms')) {
    // ---------- living manuscript: notes anchored to lines ----------
    var ms = document.getElementById('ms');
    var svg = document.getElementById('leaders');
    var notes = [].slice.call(ms.querySelectorAll('.note'));
    var lineEls = {};
    ms.querySelectorAll('.ln').forEach(function (l) { lineEls[l.dataset.n] = l; });
    function linesOf(note) {
      var r = note.dataset.lines.split('-'), a = +r[0], b = +(r[1] || r[0]), out = [];
      for (var n = a; n <= b; n++) if (lineEls[n]) out.push(lineEls[n]);
      return out;
    }
    notes.forEach(function (note) {
      var tone = 'var(' + note.dataset.tone + ')';
      note.style.setProperty('--tone', tone);
      linesOf(note).forEach(function (l) { if (!l.classList.contains('anch')) { l.classList.add('anch'); l.style.setProperty('--tone', tone); } });
      function lit(on) {
        note.classList.toggle('lit', on);
        linesOf(note).forEach(function (l) { l.classList.toggle('lit', on); });
        var p = svg.querySelector('path[data-i="' + notes.indexOf(note) + '"]');
        if (p) p.classList.toggle('lit', on);
      }
      note.addEventListener('mouseenter', function () { lit(true); });
      note.addEventListener('mouseleave', function () { lit(false); });
    });
    var NS = 'http://www.w3.org/2000/svg';
    function drawLeaders() {
      svg.innerHTML = '';
      if (innerWidth < 1080) return;
      var M = ms.getBoundingClientRect();
      notes.forEach(function (note, i) {
        var ls = linesOf(note); if (!ls.length) return;
        var right = 0, range = document.createRange();
        ls.forEach(function (l) { range.selectNodeContents(l); right = Math.max(right, range.getBoundingClientRect().right); });
        var top = ls[0].getBoundingClientRect(), bot = ls[ls.length - 1].getBoundingClientRect();
        var x1 = right - M.left + 14, yT = top.top - M.top + 5, yB = bot.bottom - M.top - 5, ym = (yT + yB) / 2;
        var nr = note.getBoundingClientRect(), x2 = nr.left - M.left - 2, y2 = nr.top - M.top + 22;
        var cx = (x1 + x2) / 2;
        var d = 'M' + (x1 - 4) + ' ' + yT + ' h4 V' + yB + ' h-4 M' + x1 + ' ' + ym +
                ' C' + cx + ' ' + ym + ' ' + cx + ' ' + y2 + ' ' + x2 + ' ' + y2;
        var p = document.createElementNS(NS, 'path');
        p.setAttribute('d', d); p.dataset.i = i;
        p.style.setProperty('--tone', note.style.getPropertyValue('--tone'));
        svg.appendChild(p);
        var len = Math.ceil(p.getTotalLength()) + 2;
        p.style.setProperty('--len', len);
        var c = document.createElementNS(NS, 'circle');
        c.setAttribute('cx', x2); c.setAttribute('cy', y2); c.setAttribute('r', 3);
        c.style.setProperty('--tone', note.style.getPropertyValue('--tone'));
        svg.appendChild(c);
        if (note.classList.contains('written')) {
          if (reduce || note.dataset.drawn) { p.style.transition = 'none'; c.style.transition = 'none'; }
          p.getBoundingClientRect();
          p.classList.add('drawn'); c.classList.add('drawn');
          note.dataset.drawn = '1';
        }
      });
    }
    var writing = document.getElementById('writing');
    function finish() { writing.classList.add('done'); writing.lastChild.textContent = notes.length + ' records · anchored'; }
    if (reduce) {
      notes.forEach(function (n) { n.classList.add('written'); });
      finish();
    } else {
      notes.forEach(function (n) { n.classList.add('pending'); });
      var started = false;
      var start = function () {
        if (started) return; started = true;
        notes.forEach(function (n, i) {
          setTimeout(function () {
            n.classList.remove('pending'); n.classList.add('written');
            drawLeaders();
            if (i === notes.length - 1) setTimeout(finish, 700);
          }, 500 + i * 750);
        });
      };
      if ('IntersectionObserver' in window) {
        new IntersectionObserver(function (e, o) { if (e[0].isIntersecting) { o.disconnect(); start(); } }, { threshold: .3 }).observe(ms);
      } else start();
    }
    var rT; addEventListener('resize', function () { clearTimeout(rT); rT = setTimeout(drawLeaders, 120); });
    if (document.fonts && document.fonts.ready) document.fonts.ready.then(drawLeaders);
    drawLeaders();
  }

  if (document.getElementById('budget')) {
    // ---------- budget playground: a simplified packer ----------
    var SECS = [
      { k: 'task', name: 'task', share: .10, color: '#1556b8' },
      { k: 'map', name: 'map', share: .10, color: '#5f6a64' },
      { k: 'hist', name: 'history', share: .20, color: '#c2401b' },
      { k: 'code', name: 'code', share: .50, color: '#07755d' },
      { k: 'conv', name: 'conv/live', share: .10, color: '#855c00' }
    ];
    // [section, id, label, score, [handle, summary, full], required]
    var ITEMS = [
      ['task', 'goal', 'Goal, state and changed files', 9, [70, 70, 70], 1],
      ['map', 'map', 'shared/ symbols', 6, [30, 90, 180]],
      ['map', 'tree', 'repo tree', 3, [20, 60, 140]],
      ['hist', 'rec:3f9a12c4', 'attempt: tenacity, not installed', 8, [18, 60, 190]],
      ['hist', 'rec:b71e0d55', 'decision: honour Retry-After first', 7.5, [18, 55, 170]],
      ['hist', 'rec:77ad01e2', 'decision: retry 429s, never 5xx', 5, [18, 50, 150]],
      ['hist', 'rec:0c44e9a1', 'note: batch size capped at 64', 4, [18, 50, 120]],
      ['code', 'sym:41', 'embed', 9, [22, 70, 420]],
      ['code', 'sym:7', 'RateLimited', 7, [20, 45, 160]],
      ['code', 'sym:12', 'backoff', 6.5, [20, 50, 260]],
      ['code', 'sym:3', 'Client.embed', 5, [22, 80, 780]],
      ['code', 'sym:15', 'batch_texts', 4, [22, 60, 340]],
      ['code', 'sym:9', 'EmbedderDown', 3, [20, 40, 110]],
      ['conv', 'conv:2', 'required: no new runtime deps', 9, [40, 40, 40], 1],
      ['conv', 'live:batch-embed', 'also touches shared/text.py', 6, [16, 40, 90]]
    ];
    var TIER = ['handle', 'summary', 'full'];
    function pack(B) {
      var st = ITEMS.map(function () { return -1; }), used = 0, carry = 0;
      function cost(i) { return st[i] < 0 ? 0 : ITEMS[i][4][st[i]]; }
      function upgrade(idxs, budget) {
        var spent = 0;
        idxs.forEach(function (i) { if (st[i] < 0 && ITEMS[i][4][0] <= budget - spent) { st[i] = 0; spent += ITEMS[i][4][0]; } });
        for (var t = 1; t < 3; t++) idxs.forEach(function (i) {
          if (st[i] === t - 1) { var d = ITEMS[i][4][t] - ITEMS[i][4][t - 1]; if (d <= budget - spent) { st[i] = t; spent += d; } }
        });
        return spent;
      }
      ITEMS.forEach(function (it, i) { if (it[5]) { st[i] = 2; used += it[4][2]; } });
      var rest = Math.max(0, B - used);
      SECS.forEach(function (s) {
        var idxs = ITEMS.map(function (_, i) { return i; }).filter(function (i) { return ITEMS[i][0] === s.k && !ITEMS[i][5]; })
          .sort(function (a, b) { return ITEMS[b][3] - ITEMS[a][3]; });
        var share = rest * s.share + carry, spent = upgrade(idxs, share);
        used += spent; carry = share - spent;
      });
      var all = ITEMS.map(function (_, i) { return i; }).filter(function (i) { return !ITEMS[i][5]; })
        .sort(function (a, b) { return ITEMS[b][3] - ITEMS[a][3]; });
      used += upgrade(all, B - used);
      return { st: st, used: used, cost: cost };
    }
    var slider = document.getElementById('budget'), outEl = document.getElementById('budgetOut');
    var rows = document.getElementById('simRows'), meter = document.getElementById('simMeter');
    var secOf = {}; SECS.forEach(function (s) { secOf[s.k] = s; });
    rows.innerHTML = ITEMS.map(function (it, i) {
      var s = secOf[it[0]];
      return '<div class="sim-row" data-i="' + i + '"><span class="sec"><i style="background:' + s.color + '"></i>' + s.name + '</span>' +
        '<span class="nm"><code>' + it[1] + '</code>' + it[2] + '</span>' +
        '<span class="tiers3" style="--tone:' + s.color + '"><span>handle</span><span>summary</span><span>full</span></span>' +
        '<span class="tok"></span></div>';
    }).join('');
    meter.innerHTML = SECS.map(function (s) { return '<div style="background:' + s.color + ';flex:0 0 0"></div>'; }).join('') + '<div style="flex:1 1 0"></div>';
    function fmt(n) { return String(n).replace(/\B(?=(\d{3})+(?!\d))/g, ','); }
    function update() {
      var B = +slider.value, r = pack(B), bySec = {};
      slider.style.setProperty('--fill', ((B - slider.min) / (slider.max - slider.min) * 100) + '%');
      outEl.textContent = fmt(B);
      [].forEach.call(rows.children, function (row, i) {
        var t = r.st[i], c = r.cost(i);
        row.classList.toggle('out', t < 0);
        [].forEach.call(row.querySelectorAll('.tiers3 span'), function (sp, j) { sp.classList.toggle('on', j === t); });
        row.querySelector('.tok').textContent = t < 0 ? 'left out' : fmt(c);
        bySec[ITEMS[i][0]] = (bySec[ITEMS[i][0]] || 0) + c;
      });
      var bars = meter.children;
      SECS.forEach(function (s, j) { bars[j].style.flex = (bySec[s.k] || 0) + ' 0 0'; });
      bars[SECS.length].style.flex = Math.max(0, B - r.used) + ' 0 0';
      meter.title = fmt(r.used) + ' of ' + fmt(B) + ' tokens used';
    }
    slider.addEventListener('input', update); update();
  }

})();
