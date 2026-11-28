// The demo in the hero: Swab's v3 panel rebuilt in HTML, on made-up files. Nothing here reads or
// touches the visitor's Mac. Its words are the app's own, in English, as the app is.
(() => {
  "use strict";

  const $ = (id) => document.getElementById(id);
  const stage = $("stage"), panel = $("panel"), scroller = $("panel-scroll"), button = $("mb-swab");
  const veil = $("veil"), dialog = $("dialog");
  if (!stage || !panel) return;
  const reduced = matchMedia("(prefers-reduced-motion: reduce)").matches;
  const isMac = /Mac|iPhone|iPad/.test(navigator.platform || navigator.userAgent);

  const GB = 1e9, MB = 1e6;
  const MIN = 60, HOUR = 3600, DAY = 86400;
  const TOTAL = 494 * GB;
  const FREE_START = 42.3 * GB;

  // ---- formatting, as swab-core's format.rs does it ----
  function bytes(n) {
    if (n < 1000) return `${Math.round(n)} bytes`;
    const units = ["KB", "MB", "GB", "TB"];
    let v = n / 1000, u = 0;
    while (v >= 999.95 && u < units.length - 1) { v /= 1000; u++; }
    return v < 10 ? `${v.toFixed(1)} ${units[u]}` : `${Math.round(v)} ${units[u]}`;
  }
  function age(secs) {
    const pl = (n, unit) => `${n} ${unit}${n === 1 ? "" : "s"} ago`;
    if (secs < 60) return "just now";
    if (secs < HOUR) return `${Math.floor(secs / 60)} min ago`;
    if (secs < DAY) return pl(Math.floor(secs / HOUR), "hour");
    if (secs < 2 * DAY) return "yesterday";
    const d = Math.floor(secs / DAY);
    if (d <= 30) return pl(d, "day");
    if (d <= 364) return pl(Math.floor(d / 30), "month");
    return pl(Math.floor(d / 365), "year");
  }
  const plural = (n, w) => `${n} ${w}${n === 1 ? "" : "s"}`;
  const esc = (s) => s.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
  function list(names) {
    if (names.length < 2) return names.join("");
    return `${names.slice(0, -1).join(", ")} and ${names[names.length - 1]}`;
  }

  // ---- the made-up Mac ----
  // safe: ticked by default; trash: goes to the Trash; app: a letter tile instead of the category icon.
  const CATALOGUE = [
    { id: "trash", name: "Trash", icon: "trash", tint: "t-gray", safe: false, trash: false, items: [
      ["Screen recording.mov", 1.12 * GB, 3 * DAY], ["Old photos.zip", 262 * MB, 9 * DAY], ["Draft.key", 41 * MB, 9 * DAY]] },
    { id: "temp", name: "App temporary files", icon: "window", tint: "t-teal", safe: true, trash: false, items: [
      ["Spotify", 486 * MB, 2 * HOUR, { app: "#1db954" }], ["Safari", 214 * MB, 39 * MIN, { app: "#1a8cff" }],
      ["Music", 67 * MB, 2 * DAY, { app: "#fa3c55", open: true }], ["Playwright browsers", 50 * MB, 61 * DAY, { reinstall: true }],
      ["Maps", 43 * MB, 9 * DAY, { app: "#34b356" }], ["Notes", 38 * MB, 25 * MIN, { app: "#e8b400" }],
      ["Preview", 22 * MB, 4 * DAY, { app: "#4a90d9" }]] },
    { id: "logs", name: "Activity and crash reports", icon: "scroll", tint: "t-amber", safe: true, trash: false, items: [
      ["Crash reports", 14 * MB, 1.2 * DAY], ["Mail", 3.2 * MB, 6 * HOUR, { app: "#2d7ff9" }], ["Install log", 1.1 * MB, 20 * DAY]] },
    { id: "xcode", name: "Xcode build files", icon: "hammer", tint: "t-blue", safe: true, trash: false, items: [
      ["Build files of Weather", 3.8 * GB, 3 * DAY], ["iOS 18.1 device support", 2.6 * GB, 34 * DAY], ["Simulator caches", 410 * MB, 3 * DAY]] },
    { id: "dev", name: "Developer downloads", icon: "package", tint: "t-violet", safe: true, trash: false, items: [
      ["npm", 1.21 * GB, 12 * DAY], ["Homebrew", 640 * MB, 5 * DAY], ["Cargo", 380 * MB, 2 * DAY], ["pip", 210 * MB, 40 * DAY]] },
    { id: "archives", name: "Saved Xcode builds", icon: "archive", tint: "t-indigo", safe: false, trash: true, items: [
      ["Weather 1.2", 318 * MB, 95 * DAY]] },
    { id: "installers", name: "Old installers", icon: "download", tint: "t-orange", safe: false, trash: true, items: [
      ["Blender 4.2.dmg", 382 * MB, 70 * DAY], ["HandBrake.dmg", 28 * MB, 130 * DAY]] },
  ];

  let cats, free, phase, run, scannedAt, focusKey;
  function fresh() {
    cats = CATALOGUE.map((c) => ({
      ...c, expanded: false, shown: true,
      items: c.items.map(([name, size, ago, extra = {}], i) => ({
        key: `${c.id}-${i}`, name, size, ago, ...extra,
        ticked: c.safe && !extra.open && !extra.reinstall,
      })),
    }));
    free = FREE_START; phase = "list"; run = null; scannedAt = Date.now();
  }
  fresh();

  const live = (c) => c.items.filter((i) => !i.open);
  const ready = () => cats.reduce((s, c) => s + c.items.reduce((t, i) => t + (i.ticked && !i.open ? i.size : 0), 0), 0);
  const catSize = (c) => c.items.reduce((t, i) => t + i.size, 0);
  const catTicked = (c) => c.items.reduce((t, i) => t + (i.ticked ? i.size : 0), 0);
  function tickState(c) {
    const t = live(c).filter((i) => i.ticked).length;
    return t === 0 ? "none" : t === live(c).length ? "all" : "some";
  }

  // ---- drawing ----
  const icon = (name) => `<svg aria-hidden="true"><use href="#i-${name}"/></svg>`;
  function catFacts(c) {
    const f = [];
    const st = tickState(c);
    if (st === "some") f.push(`${live(c).filter((i) => i.ticked).length} of ${live(c).length} ticked`);
    else f.push(plural(c.items.length, "item"));
    if (c.items.length) f.push(`used ${age(Math.min(...c.items.map((i) => i.ago)))}`);
    if (c.trash) f.push("to Trash");
    return f.join(" · ");
  }
  function itemLine(c, i) {
    if (i.open) return [`${i.name} is open: quit it to clean this`, true];
    if (i.reinstall) return ["Comes back only if you reinstall it", true];
    return [`used ${age(i.ago)}`, false];
  }
  function gauge(id, label, value, colour) {
    const len = 122.5; // 270° of a circle of radius 26
    return `<div class="gauge" id="g-${id}">
      <svg viewBox="0 0 64 64" aria-hidden="true"><circle class="g-track" cx="32" cy="32" r="26" stroke-dasharray="${len} 200"/>
      <circle class="g-val" cx="32" cy="32" r="26" stroke="${colour}" stroke-dasharray="${len} 200" stroke-dashoffset="${len * (1 - value / 100)}"/></svg>
      <div class="g-num"><span>${Math.round(value)}</span><small>%</small></div>
      <div class="g-label">${label}</div>${id === "mem" ? `<div class="g-sub">${(16 * value / 100).toFixed(1)} GB of 16 GB</div>` : ""}</div>`;
  }

  function summary() {
    if (phase === "scanning") return `<p class="summary">Looking for space you can free…</p>`;
    const r = ready();
    if (cats.every((c) => c.items.length === 0)) return `<p class="summary">Nothing to clean up right now: your Mac is tidy.</p>`;
    if (r === 0) return `<p class="summary">Nothing is ticked. Tick what you want to remove below.</p>`;
    const heavy = cats.filter((c) => catTicked(c) > 0).sort((a, b) => catTicked(b) - catTicked(a)).slice(0, 3);
    const safely = cats.every((c) => c.safe || catTicked(c) === 0);
    const parts = heavy.map((c, n) => {
      const after = n === heavy.length - 1 ? "." : n === heavy.length - 2 ? " and" : ",";
      return `<span class="mini ${c.tint}">${icon(c.icon)}</span><b>${c.name}${after}</b>`;
    });
    return `<p class="summary">Swab can free <b>${bytes(r)}</b> ${safely ? "safely, mostly from" : "mostly from"} ${parts.join(" ")} You'll then have <b>${bytes(free + r)}</b> free.</p>`;
  }

  function header() {
    const r = ready();
    let right;
    if (phase === "done") right = `${bytes(run.deleted)} <span>freed</span>`;
    else if (phase === "cleaning") right = `${bytes(run.total)} <span>to free</span>`;
    else if (phase === "scanning" && r === 0) right = `… <span>can go</span>`;
    else right = `${bytes(r)} <span>can go</span>`;
    const go = phase === "list" ? r : 0;
    const used = TOTAL - free;
    return `<div class="p-sec">
      <div class="figures"><div class="fig-free">${bytes(free)} <span>free</span></div><div class="fig-go">${right}</div></div>
      <div class="diskbar" aria-hidden="true"><i class="used" style="width:${((used - go) / TOTAL) * 100}%"></i><i class="go" style="width:${(go / TOTAL) * 100}%"></i></div>
      <div class="legend"><span><i style="background:var(--p-used)"></i>Used ${bytes(used)}</span><span><i style="background:var(--teal-bright)"></i>Can go ${bytes(go)}</span><span><i style="background:var(--p-track)"></i>Free ${bytes(free)}</span></div>
      ${phase === "list" || phase === "scanning" ? summary() + cleanButton() : ""}
    </div>`;
  }
  function cleanButton() {
    const r = ready();
    const label = phase === "scanning" ? "Scanning…" : r === 0 ? "Nothing to clean" : `Clean Up ${bytes(r)} <kbd>⌘⌫</kbd>`;
    return `<button type="button" class="pbtn pbtn-primary pbtn-wide" data-act="clean" ${phase !== "list" || r === 0 ? "disabled" : ""}>${label}</button>`;
  }

  function rows() {
    const out = [];
    for (const c of cats) {
      if (!c.shown) continue;
      const st = tickState(c);
      const size = catSize(c);
      const maxSize = Math.max(...cats.map(catSize), 1);
      out.push(`<li class="row" data-cat="${c.id}">
        <input type="checkbox" data-key="${c.id}" aria-label="${c.name}" ${st === "all" ? "checked" : ""} ${c.items.length === 0 ? "disabled" : ""}>
        <span class="tile-sm ${c.tint}">${icon(c.icon)}</span>
        <span class="r-main"><span class="r-title">${c.name}</span><span class="r-sub">${c.items.length ? catFacts(c) : "Nothing here"}</span></span>
        <span class="r-size">${size ? bytes(size) : "—"}<span class="r-meter"><i class="${c.tint}" style="width:${(size / maxSize) * 100}%;background:currentColor"></i></span></span>
        <button type="button" class="r-open" data-open="${c.id}" aria-expanded="${c.expanded}" aria-label="Show ${c.name}" ${c.items.length ? "" : "disabled"}>${icon("chevron")}</button>
      </li>`);
      if (c.expanded) {
        for (const i of c.items) {
          const [line, warn] = itemLine(c, i);
          const tile = i.app
            ? `<span class="app-tile" style="background:${i.app}" aria-hidden="true">${esc(i.name[0])}</span>`
            : `<span class="tile-sm ${c.tint}" style="width:24px;height:24px">${icon(c.icon)}</span>`;
          out.push(`<li class="row child">
            ${i.open ? `<svg class="r-lock" aria-hidden="true"><use href="#i-lock"/></svg>` : `<input type="checkbox" data-key="${i.key}" aria-label="${esc(i.name)}" ${i.ticked ? "checked" : ""}>`}
            ${tile}
            <span class="r-main"><span class="r-title">${esc(i.name)}</span><span class="r-sub${warn ? " warn" : ""}">${esc(line)}</span></span>
            <span class="r-size">${bytes(i.size)}${warn ? `<small>${age(i.ago)}</small>` : ""}</span>
          </li>`);
        }
      }
    }
    return `<ul class="rows" aria-label="What can go">${out.join("")}</ul>`;
  }

  let appMode = "memory";
  const APPS = {
    memory: [["Safari", "#1a8cff", 1.9 * GB], ["Xcode", "#147efb", 1.6 * GB], ["Spotify", "#1db954", 640 * MB], ["Mail", "#2d7ff9", 410 * MB], ["Photos", "#f5a623", 330 * MB]],
    cpu: [["Xcode", "#147efb", 22], ["Safari", "#1a8cff", 9.4], ["Photos", "#f5a623", 3.8], ["Spotify", "#1db954", 1.6], ["Mail", "#2d7ff9", 0.7]],
  };
  function topApps() {
    const data = APPS[appMode];
    return `<div class="p-sec top-apps">
      <div class="sec-head">Busiest apps <span class="seg" role="group" aria-label="Sort by">
        <button type="button" data-mode="memory" aria-pressed="${appMode === "memory"}">Memory</button>
        <button type="button" data-mode="cpu" aria-pressed="${appMode === "cpu"}">CPU</button></span></div>
      <ul class="app-rows">${data.map(([n, col, v]) => `<li><span class="app-tile" style="background:${col}" aria-hidden="true">${n[0]}</span><span>${n}</span>
        <span class="val">${appMode === "cpu" ? `${v} %` : bytes(v)}</span></li>`).join("")}</ul>
    </div>`;
  }

  function cleaning() {
    const pct = run.total ? (run.freed / run.total) * 100 : 0;
    return `<div class="p-sec" aria-live="polite">
      <div><b>${run.stopping ? "Stopping…" : run.current ? `Removing ${esc(run.current)}` : "Starting…"}</b></div>
      <div class="progress"><i style="width:${pct}%"></i></div>
      <div class="p-muted">${bytes(run.freed)} of ${bytes(run.total)} freed</div>
      <button type="button" class="pbtn pbtn-wide" data-act="stop" ${run.stopping ? "disabled" : ""}>Stop</button>
      <p class="p-muted" style="margin-top:8px;font-size:12.5px">Stop leaves everything not yet reached as it is.</p>
    </div>`;
  }

  function result() {
    const lines = [];
    lines.push(`<p>macOS now shows ${bytes(free)} free, ${bytes(run.deleted)} more than before.</p>`);
    if (run.trashedCount) lines.push(`<p>${plural(run.trashedCount, "item")} (${bytes(run.trashed)}) went to the Trash: empty it to get that space, or put them back from there.</p>`);
    const open = cats.flatMap((c) => c.items.filter((i) => i.open));
    if (open.length) lines.push(`<p>Quitting ${list(open.map((i) => i.name))} would free ${bytes(open.reduce((s, i) => s + i.size, 0))} more: quit, then scan again.</p>`);
    if (run.stopped) lines.push(`<p class="p-muted">You stopped the clean-up: everything not reached is still there.</p>`);
    const per = run.byCat.filter((b) => b.count);
    return `<div class="p-sec" aria-live="polite">
      <div class="result-head"><svg aria-hidden="true"><use href="#i-check"/></svg>Freed ${bytes(run.deleted)}</div>
      <ul class="rows" style="padding:0">${per.map((b) => `<li class="row child" style="padding-left:0;grid-template-columns:30px 1fr auto">
        <span class="tile-sm ${b.cat.tint}">${icon(b.cat.icon)}</span>
        <span class="r-main"><span class="r-title">${b.cat.name}</span><span class="r-sub">${plural(b.count, "item")}${b.cat.trash ? " · to Trash" : ""}</span></span>
        <span class="r-size">${bytes(b.bytes)}</span></li>`).join("")}</ul>
      <div class="result-lines">${lines.join("")}</div>
      <button type="button" class="pbtn pbtn-primary pbtn-wide" data-act="done">Done</button>
    </div>`;
  }

  function foot() {
    const mins = Math.floor((Date.now() - scannedAt) / 60000);
    const when = phase === "scanning" ? "Scanning…" : `Scanned ${mins < 1 ? "just now" : age(mins * 60)}`;
    const mod = isMac ? "⌘" : "Ctrl ";
    return `<div class="p-foot"><span class="grow">${when}</span>
      <button type="button" class="linkbtn" data-act="scan" ${phase === "list" ? "" : "disabled"}>Scan Again <kbd>${mod}R</kbd></button>
      <button type="button" class="linkbtn" data-act="quit">Quit <kbd>${mod}Q</kbd></button></div>`;
  }

  let gaugeValues = { mem: 61, cpu: 14, gpu: 6 };
  function draw() {
    const active = document.activeElement;
    const hadFocus = panel.contains(active);
    if (hadFocus) focusKey = active.dataset.key || active.dataset.open || active.dataset.act || active.dataset.mode || null;
    let body = `<div class="p-head">${icon("laptop")}<span>MacBook Air</span></div>
      <div class="p-sec gauges">${gauge("mem", "Memory", gaugeValues.mem, "#3b7de8")}${gauge("cpu", "CPU", gaugeValues.cpu, "#2fb99c")}${gauge("gpu", "GPU", gaugeValues.gpu, "#2fb99c")}</div>`;
    body += header();
    if (phase === "list" || phase === "scanning") body += `<div class="p-sec" style="padding:4px 0">${rows()}</div>`;
    else if (phase === "cleaning") body += cleaning();
    else if (phase === "done") body += result();
    body += topApps();
    scroller.innerHTML = body;
    const old = panel.querySelector(".p-foot");
    if (old) old.remove();
    panel.insertAdjacentHTML("beforeend", foot());
    $("mb-free").textContent = bytes(free);
    button.setAttribute("aria-label", `Swab, ${bytes(free)} free`);
    if (hadFocus && focusKey && !panel.contains(document.activeElement)) {
      const el = panel.querySelector(`[data-key="${focusKey}"],[data-open="${focusKey}"],[data-act="${focusKey}"],[data-mode="${focusKey}"]`);
      if (el && !el.disabled) el.focus({ preventScroll: true });
    }
  }

  // ---- gauges, every 2 s while the panel is open ----
  function drift(v, lo, hi, step) { return Math.min(hi, Math.max(lo, v + (Math.random() - 0.5) * step)); }
  setInterval(() => {
    if (panel.hidden || document.hidden || reduced) return;
    gaugeValues = { mem: drift(gaugeValues.mem, 52, 74, 5), cpu: drift(gaugeValues.cpu, 4, 38, 10), gpu: drift(gaugeValues.gpu, 1, 22, 6) };
    for (const [id, v] of Object.entries(gaugeValues)) {
      const g = $(`g-${id}`);
      if (!g) continue;
      g.querySelector(".g-val").setAttribute("stroke-dashoffset", 122.5 * (1 - v / 100));
      g.querySelector(".g-num span").textContent = Math.round(v);
      const sub = g.querySelector(".g-sub");
      if (sub) sub.textContent = `${(16 * v / 100).toFixed(1)} GB of 16 GB`;
    }
  }, 2000);

  // ---- actions ----
  function scan() {
    phase = "scanning";
    cats.forEach((c) => { c.shown = false; c.expanded = false; });
    draw();
    let n = 0;
    const step = () => {
      if (n < cats.length) { cats[n++].shown = true; draw(); setTimeout(step, reduced ? 0 : 140); }
      else { phase = "list"; scannedAt = Date.now(); draw(); if (document.activeElement === scroller) focusFirst(); }
    };
    setTimeout(step, reduced ? 0 : 250);
  }

  // focus the first row; while the scan runs, hold focus on the panel itself
  function focusFirst() {
    const first = scroller.querySelector(".rows input:not([disabled])");
    (first || scroller).focus({ preventScroll: true });
  }

  let opener = null;
  function openPanel() {
    panel.hidden = false;
    stage.classList.add("opened");
    button.setAttribute("aria-expanded", "true");
    if (!openPanel.done) { openPanel.done = true; scan(); } else draw();
    placeHint();
    scroller.scrollTop = 0;
    focusFirst();
  }
  function closePanel() {
    if (phase === "cleaning" || !dialog.hidden) return;
    panel.hidden = true;
    button.setAttribute("aria-expanded", "false");
    button.focus({ preventScroll: true });
  }

  function confirmOpen() {
    if (phase !== "list" || ready() === 0) return;
    let del = 0, tr = 0;
    for (const c of cats) for (const i of c.items) if (i.ticked && !i.open) c.trash ? tr++ : del++;
    const parts = [];
    if (del) parts.push(`${plural(del, "item")} will be deleted permanently and cannot be recovered.`);
    if (tr) parts.push(`${plural(tr, "item")} will be moved to the Trash.`);
    $("dlg-title").textContent = `Clean up ${bytes(ready())}?`;
    $("dlg-text").textContent = parts.join(" ");
    opener = document.activeElement;
    veil.hidden = false; dialog.hidden = false;
    scroller.inert = true;
    $("dlg-cancel").focus({ preventScroll: true });
  }
  function confirmClose() {
    veil.hidden = true; dialog.hidden = true;
    scroller.inert = false;
    if (opener && panel.contains(opener)) opener.focus({ preventScroll: true });
  }

  function clean() {
    confirmClose();
    const queue = [];
    for (const c of cats) for (const i of c.items) if (i.ticked && !i.open) queue.push([c, i]);
    run = { total: queue.reduce((s, [, i]) => s + i.size, 0), freed: 0, deleted: 0, trashed: 0, trashedCount: 0,
      byCat: cats.map((c) => ({ cat: c, count: 0, bytes: 0 })), current: null, stopping: false, stopped: false };
    phase = "cleaning";
    draw();
    scroller.scrollTop = 0;
    panel.querySelector('[data-act="stop"]').focus({ preventScroll: true });
    const tick = reduced ? 120 : Math.max(140, 3400 / queue.length);
    const next = () => {
      if (run.stopping) { run.stopped = true; return finish(); }
      const job = queue.shift();
      if (!job) return finish();
      const [c, i] = job;
      run.current = i.name;
      run.freed += i.size;
      const b = run.byCat.find((x) => x.cat === c);
      b.count++; b.bytes += i.size;
      if (c.trash) { run.trashed += i.size; run.trashedCount++; } else { run.deleted += i.size; free += i.size; }
      c.items = c.items.filter((x) => x !== i);
      draw();
      setTimeout(next, tick);
    };
    setTimeout(next, tick);
  }
  function finish() {
    phase = "done";
    $("demo-reset") && ($("demo-reset").hidden = false);
    draw();
    scroller.scrollTop = 0;
    const done = panel.querySelector('[data-act="done"]');
    if (done) done.focus({ preventScroll: true });
  }

  function setTick(key, on) {
    const cat = cats.find((c) => c.id === key);
    if (cat) live(cat).forEach((i) => (i.ticked = on));
    else for (const c of cats) for (const i of c.items) if (i.key === key) i.ticked = on;
    draw();
  }

  // the hint's arrow points at Swab's item, wherever the menu bar puts it
  const hint = $("hint");
  function placeHint() {
    if (!hint) return;
    const s = stage.getBoundingClientRect(), b = button.getBoundingClientRect();
    hint.style.right = `${Math.max(8, s.right - (b.left + b.width / 2) - 22)}px`;
    // the panel hangs under the item, kept inside the desktop
    if (innerWidth > 640) panel.style.right = `${Math.max(8, s.right - (b.left + b.width / 2) - panel.offsetWidth / 2 || 8)}px`;
  }
  placeHint();
  addEventListener("resize", placeHint);

  // ---- events ----
  button.addEventListener("click", () => (panel.hidden ? openPanel() : closePanel()));
  button.addEventListener("keydown", (e) => { if (e.key === "Escape" && !panel.hidden) { e.preventDefault(); closePanel(); } });
  document.addEventListener("pointerdown", (e) => {
    if (!panel.hidden && !panel.contains(e.target) && !button.contains(e.target)) closePanel();
  });
  panel.addEventListener("change", (e) => { if (e.target.dataset.key) setTick(e.target.dataset.key, e.target.checked); });
  panel.addEventListener("click", (e) => {
    const t = e.target.closest("button");
    if (!t || t.disabled) return;
    if (t.dataset.open) { const c = cats.find((x) => x.id === t.dataset.open); c.expanded = !c.expanded; draw(); }
    else if (t.dataset.mode) { appMode = t.dataset.mode; draw(); }
    else if (t.id === "dlg-cancel") confirmClose();
    else if (t.id === "dlg-clean") clean();
    else switch (t.dataset.act) {
      case "clean": confirmOpen(); break;
      case "stop": run.stopping = true; draw(); break;
      case "done": phase = "list"; run = null; scannedAt = Date.now(); draw(); break;
      case "scan": scan(); break;
      case "quit": closePanel(); break;
    }
  });
  // set the indeterminate marks after each draw
  new MutationObserver(() => {
    for (const c of cats) {
      const box = panel.querySelector(`input[data-key="${c.id}"]`);
      if (box) box.indeterminate = tickState(c) === "some";
    }
  }).observe(scroller, { childList: true });

  panel.addEventListener("keydown", (e) => {
    const mod = e.metaKey || e.ctrlKey;
    if (!dialog.hidden) {
      // As in the app: Return and Escape cancel; only a click on Clean Up, or ⌘⌫, cleans.
      if (e.key === "Enter" || e.key === "Escape") { e.preventDefault(); confirmClose(); }
      else if (mod && e.key === "Backspace") { e.preventDefault(); clean(); }
      else if (e.key === "Tab") { e.preventDefault(); (document.activeElement === $("dlg-cancel") ? $("dlg-clean") : $("dlg-cancel")).focus({ preventScroll: true }); }
      return;
    }
    if (mod && e.key === "Backspace") { e.preventDefault(); confirmOpen(); return; }
    if (mod && (e.key === "r" || e.key === "R")) { e.preventDefault(); if (phase === "list") scan(); return; }
    if (mod && (e.key === "q" || e.key === "Q")) { e.preventDefault(); closePanel(); return; }
    if (e.key === "Escape") { e.preventDefault(); closePanel(); return; }
    const t = e.target;
    if (t === scroller && (e.key === "ArrowDown" || e.key === "ArrowUp")) { e.preventDefault(); focusFirst(); return; }
    if (!(t instanceof HTMLInputElement) && !t.dataset.open) return;
    const boxes = [...panel.querySelectorAll(".rows input[type=checkbox]")];
    const idx = boxes.indexOf(t);
    const key = t.dataset.key || t.dataset.open;
    const cat = cats.find((c) => c.id === key) || cats.find((c) => c.items.some((i) => i.key === key));
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      const n = boxes[Math.min(boxes.length - 1, Math.max(0, idx + (e.key === "ArrowDown" ? 1 : -1)))];
      if (n) { n.focus({ preventScroll: true }); const r = n.closest(".row").getBoundingClientRect(), v = scroller.getBoundingClientRect(); if (r.top < v.top) scroller.scrollTop -= v.top - r.top; else if (r.bottom > v.bottom) scroller.scrollTop += r.bottom - v.bottom; }
    } else if ((e.key === "ArrowRight" || e.key === "Enter") && cat && cat.id === key) {
      e.preventDefault(); cat.expanded = true; draw();
    } else if (e.key === "ArrowLeft" && cat) {
      e.preventDefault(); cat.expanded = false; focusKey = cat.id; draw();
      const b = panel.querySelector(`input[data-key="${cat.id}"]`); if (b) b.focus({ preventScroll: true });
    }
  });

  const reset = $("demo-reset");
  if (reset) reset.addEventListener("click", () => { fresh(); reset.hidden = true; openPanel.done = true; if (panel.hidden) openPanel(); else draw(); });
})();
