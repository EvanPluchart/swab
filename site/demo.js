(() => {
  "use strict";

  const byId = (id) => document.getElementById(id);

  const desktop = byId("stage");
  const panel = byId("panel");
  const panelScroll = byId("panel-scroll");
  const menubarItem = byId("menubar-swab");
  const veil = byId("veil");
  const dialog = byId("dialog");
  const clock = byId("menubar-clock");

  if (!desktop || !panel) {
    return;
  }

  const prefersReducedMotion = matchMedia("(prefers-reduced-motion: reduce)").matches;
  const desktopLayout = matchMedia("(min-width: 900px)");
  const onAppleDevice = /Mac|iPhone|iPad/.test(navigator.platform || navigator.userAgent);
  const shortcutKey = onAppleDevice ? "⌘" : "Ctrl ";

  const GB = 1e9;
  const MB = 1e6;
  const MINUTE = 60;
  const HOUR = 3600;
  const DAY = 86400;
  const DISK_SIZE = 494 * GB;
  const FREE_AT_START = 42.3 * GB;
  const MEMORY_SIZE_GB = 16;
  const GAUGE_ARC_LENGTH = 122.5;

  if (onAppleDevice) {
    document.documentElement.classList.add("apple-glyph");
  }

  function formatBytes(count) {
    if (count < 1000) {
      return `${Math.round(count)} bytes`;
    }

    const units = ["KB", "MB", "GB", "TB"];
    let value = count / 1000;
    let unitIndex = 0;
    while (value >= 999.95 && unitIndex < units.length - 1) {
      value /= 1000;
      unitIndex++;
    }

    if (value < 10) {
      return `${value.toFixed(1)} ${units[unitIndex]}`;
    }
    return `${Math.round(value)} ${units[unitIndex]}`;
  }

  function plural(count, word) {
    if (count === 1) {
      return `${count} ${word}`;
    }
    return `${count} ${word}s`;
  }

  function formatAge(seconds) {
    if (seconds < MINUTE) {
      return "just now";
    }
    if (seconds < HOUR) {
      return `${Math.floor(seconds / MINUTE)} min ago`;
    }
    if (seconds < DAY) {
      return `${plural(Math.floor(seconds / HOUR), "hour")} ago`;
    }
    if (seconds < 2 * DAY) {
      return "yesterday";
    }

    const days = Math.floor(seconds / DAY);
    if (days <= 30) {
      return `${plural(days, "day")} ago`;
    }
    if (days <= 364) {
      return `${plural(Math.floor(days / 30), "month")} ago`;
    }
    return `${plural(Math.floor(days / 365), "year")} ago`;
  }

  function escapeHtml(text) {
    const entities = { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" };
    return text.replace(/[&<>"]/g, (character) => entities[character]);
  }

  function joinNames(names) {
    if (names.length < 2) {
      return names.join("");
    }
    return `${names.slice(0, -1).join(", ")} and ${names[names.length - 1]}`;
  }

  const CATALOGUE = [
    {
      id: "trash", name: "Trash", icon: "trash", tint: "tint-gray", tickedByDefault: false, toTrash: false,
      items: [
        ["Screen recording.mov", 1.12 * GB, 3 * DAY],
        ["Old photos.zip", 262 * MB, 9 * DAY],
        ["Draft.key", 41 * MB, 9 * DAY],
      ],
    },

    {
      id: "temp", name: "App temporary files", icon: "window", tint: "tint-teal", tickedByDefault: true, toTrash: false,
      items: [
        ["Spotify", 486 * MB, 2 * HOUR, { appColour: "#1db954" }],
        ["Safari", 214 * MB, 39 * MINUTE, { appColour: "#1a8cff" }],
        ["Music", 67 * MB, 2 * DAY, { appColour: "#fa3c55", appIsOpen: true }],
        ["Playwright browsers", 50 * MB, 61 * DAY, { onlyByReinstall: true }],
        ["Maps", 43 * MB, 9 * DAY, { appColour: "#34b356" }],
        ["Notes", 38 * MB, 25 * MINUTE, { appColour: "#e8b400" }],
        ["Preview", 22 * MB, 4 * DAY, { appColour: "#4a90d9" }],
      ],
    },

    {
      id: "logs", name: "Activity and crash reports", icon: "scroll", tint: "tint-amber", tickedByDefault: true, toTrash: false,
      items: [
        ["Crash reports", 14 * MB, 1.2 * DAY],
        ["Mail", 3.2 * MB, 6 * HOUR, { appColour: "#2d7ff9" }],
        ["Install log", 1.1 * MB, 20 * DAY],
      ],
    },

    {
      id: "xcode", name: "Xcode build files", icon: "hammer", tint: "tint-blue", tickedByDefault: true, toTrash: false,
      items: [
        ["Build files of Weather", 3.8 * GB, 3 * DAY],
        ["iOS 18.1 device support", 2.6 * GB, 34 * DAY],
        ["Simulator caches", 410 * MB, 3 * DAY],
      ],
    },

    {
      id: "dev", name: "Developer downloads", icon: "package", tint: "tint-violet", tickedByDefault: true, toTrash: false,
      items: [
        ["npm", 1.21 * GB, 12 * DAY],
        ["Homebrew", 640 * MB, 5 * DAY],
        ["Cargo", 380 * MB, 2 * DAY],
        ["pip", 210 * MB, 40 * DAY],
      ],
    },

    {
      id: "archives", name: "Saved Xcode builds", icon: "archive", tint: "tint-indigo", tickedByDefault: false, toTrash: true,
      items: [
        ["Weather 1.2", 318 * MB, 95 * DAY],
      ],
    },

    {
      id: "installers", name: "Old installers", icon: "download", tint: "tint-orange", tickedByDefault: false, toTrash: true,
      items: [
        ["Blender 4.2.dmg", 382 * MB, 70 * DAY],
        ["HandBrake.dmg", 28 * MB, 130 * DAY],
      ],
    },
  ];

  const BUSIEST_APPS = {
    memory: [
      ["Safari", "#1a8cff", 1.9 * GB],
      ["Xcode", "#147efb", 1.6 * GB],
      ["Spotify", "#1db954", 640 * MB],
      ["Mail", "#2d7ff9", 410 * MB],
      ["Photos", "#f5a623", 330 * MB],
    ],

    cpu: [
      ["Xcode", "#147efb", 22],
      ["Safari", "#1a8cff", 9.4],
      ["Photos", "#f5a623", 3.8],
      ["Spotify", "#1db954", 1.6],
      ["Mail", "#2d7ff9", 0.7],
    ],
  };

  let categories = [];
  let freeSpace = FREE_AT_START;
  let phase = "list";
  let cleanup = null;
  let scannedAt = Date.now();
  let focusedKey = null;
  let busiestBy = "memory";
  let gaugeValues = { memory: 61, cpu: 14, gpu: 6 };
  let scanDone = false;
  let elementBeforeDialog = null;

  function startFresh() {
    categories = CATALOGUE.map((category) => {
      const items = category.items.map(([name, size, age, details = {}], index) => {
        const ticked = category.tickedByDefault && !details.appIsOpen && !details.onlyByReinstall;
        return { key: `${category.id}-${index}`, name, size, age, ...details, ticked };
      });
      return { ...category, items, expanded: false, shown: true };
    });

    freeSpace = FREE_AT_START;
    phase = "list";
    cleanup = null;
    scannedAt = Date.now();
  }

  function cleanableItems(category) {
    return category.items.filter((item) => !item.appIsOpen);
  }

  function categorySize(category) {
    return category.items.reduce((total, item) => total + item.size, 0);
  }

  function tickedSize(category) {
    return category.items.reduce((total, item) => total + (item.ticked ? item.size : 0), 0);
  }

  function readyToGo() {
    return categories.reduce((total, category) => total + tickedSize(category), 0);
  }

  function tickState(category) {
    const cleanable = cleanableItems(category);
    const tickedCount = cleanable.filter((item) => item.ticked).length;

    if (tickedCount === 0) {
      return "none";
    }
    if (tickedCount === cleanable.length) {
      return "all";
    }
    return "some";
  }

  function iconMarkup(name) {
    return `<svg aria-hidden="true"><use href="#i-${name}"/></svg>`;
  }

  function categoryFacts(category) {
    const facts = [];

    if (tickState(category) === "some") {
      const cleanable = cleanableItems(category);
      const tickedCount = cleanable.filter((item) => item.ticked).length;
      facts.push(`${tickedCount} of ${cleanable.length} ticked`);
    } else {
      facts.push(plural(category.items.length, "item"));
    }

    if (category.items.length > 0) {
      const newestAge = Math.min(...category.items.map((item) => item.age));
      facts.push(`used ${formatAge(newestAge)}`);
    }

    if (category.toTrash) {
      facts.push("to Trash");
    }

    return facts.join(" · ");
  }

  function itemDetail(item) {
    if (item.appIsOpen) {
      return { text: `${item.name} is open: quit it to clean this`, isWarning: true };
    }
    if (item.onlyByReinstall) {
      return { text: "Comes back only if you reinstall it", isWarning: true };
    }
    return { text: `used ${formatAge(item.age)}`, isWarning: false };
  }

  function memoryDetail(percent) {
    const usedGb = (MEMORY_SIZE_GB * percent / 100).toFixed(1);
    return `${usedGb} GB of ${MEMORY_SIZE_GB} GB`;
  }

  function gaugeMarkup(id, label, percent, colour) {
    const offset = GAUGE_ARC_LENGTH * (1 - percent / 100);
    const detail = id === "memory" ? `<div class="gauge-detail">${memoryDetail(percent)}</div>` : "";

    return `<div class="gauge" id="gauge-${id}">
      <svg viewBox="0 0 64 64" aria-hidden="true">
        <circle class="gauge-track" cx="32" cy="32" r="26" stroke-dasharray="${GAUGE_ARC_LENGTH} 200"/>
        <circle class="gauge-value" cx="32" cy="32" r="26" stroke="${colour}" stroke-dasharray="${GAUGE_ARC_LENGTH} 200" stroke-dashoffset="${offset}"/>
      </svg>
      <div class="gauge-number"><span>${Math.round(percent)}</span><small>%</small></div>
      <div class="gauge-label">${label}</div>
      ${detail}
    </div>`;
  }

  function summaryMarkup() {
    if (phase === "scanning") {
      return `<p class="summary">Looking for space you can free…</p>`;
    }

    const ready = readyToGo();
    const nothingLeft = categories.every((category) => category.items.length === 0);
    if (nothingLeft) {
      return `<p class="summary">Nothing to clean up right now: your Mac is tidy.</p>`;
    }
    if (ready === 0) {
      return `<p class="summary">Nothing is ticked. Tick what you want to remove below.</p>`;
    }

    const tickedCategories = categories.filter((category) => tickedSize(category) > 0);
    const heaviestFirst = tickedCategories.sort((a, b) => tickedSize(b) - tickedSize(a));
    const heaviest = heaviestFirst.slice(0, 3);

    const named = heaviest.map((category, index) => {
      let punctuation = ",";
      if (index === heaviest.length - 1) {
        punctuation = ".";
      } else if (index === heaviest.length - 2) {
        punctuation = " and";
      }
      return `<span class="mini ${category.tint}">${iconMarkup(category.icon)}</span><b>${category.name}${punctuation}</b>`;
    });

    const onlySafeTicked = categories.every((category) => category.tickedByDefault || tickedSize(category) === 0);
    const lead = onlySafeTicked ? "safely, mostly from" : "mostly from";

    return `<p class="summary">Swab can free <b>${formatBytes(ready)}</b> ${lead} ${named.join(" ")} You'll then have <b>${formatBytes(freeSpace + ready)}</b> free.</p>`;
  }

  function cleanButtonMarkup() {
    const ready = readyToGo();

    let label = `Clean Up ${formatBytes(ready)} <kbd>⌘⌫</kbd>`;
    if (phase === "scanning") {
      label = "Scanning…";
    } else if (ready === 0) {
      label = "Nothing to clean";
    }

    const disabled = phase !== "list" || ready === 0 ? "disabled" : "";
    return `<button type="button" class="panel-button panel-button-primary panel-button-wide" data-act="clean" ${disabled}>${label}</button>`;
  }

  function figuresMarkup() {
    const ready = readyToGo();

    let rightFigure = `${formatBytes(ready)} <span>can go</span>`;
    if (phase === "done") {
      rightFigure = `${formatBytes(cleanup.deletedBytes)} <span>freed</span>`;
    } else if (phase === "cleaning") {
      rightFigure = `${formatBytes(cleanup.totalBytes)} <span>to free</span>`;
    } else if (phase === "scanning" && ready === 0) {
      rightFigure = `… <span>can go</span>`;
    }

    const canGo = phase === "list" ? ready : 0;
    const used = DISK_SIZE - freeSpace;
    const usedWidth = ((used - canGo) / DISK_SIZE) * 100;
    const canGoWidth = (canGo / DISK_SIZE) * 100;
    const showsSummary = phase === "list" || phase === "scanning";

    return `<div class="panel-section">
      <div class="figures">
        <div class="figure-free">${formatBytes(freeSpace)} <span>free</span></div>
        <div class="figure-go">${rightFigure}</div>
      </div>
      <div class="diskbar" aria-hidden="true"><i class="used" style="width:${usedWidth}%"></i><i class="go" style="width:${canGoWidth}%"></i></div>
      <div class="legend">
        <span><i style="background:var(--panel-used)"></i>Used ${formatBytes(used)}</span>
        <span><i style="background:var(--teal-bright)"></i>Can go ${formatBytes(canGo)}</span>
        <span><i style="background:var(--panel-track)"></i>Free ${formatBytes(freeSpace)}</span>
      </div>
      ${showsSummary ? summaryMarkup() + cleanButtonMarkup() : ""}
    </div>`;
  }

  function categoryRowMarkup(category, largestSize) {
    const size = categorySize(category);
    const isEmpty = category.items.length === 0;
    const checked = tickState(category) === "all" ? "checked" : "";
    const facts = isEmpty ? "Nothing here" : categoryFacts(category);
    const sizeText = size > 0 ? formatBytes(size) : "—";
    const meterWidth = (size / largestSize) * 100;

    return `<li class="row">
      <input type="checkbox" data-key="${category.id}" aria-label="${category.name}" ${checked} ${isEmpty ? "disabled" : ""}>
      <span class="category-icon ${category.tint}">${iconMarkup(category.icon)}</span>
      <span class="row-text"><span class="row-title">${category.name}</span><span class="row-detail">${facts}</span></span>
      <span class="row-size">${sizeText}<span class="row-meter"><i class="${category.tint}" style="width:${meterWidth}%"></i></span></span>
      <button type="button" class="row-expand" data-open="${category.id}" aria-expanded="${category.expanded}" aria-label="Show ${category.name}" ${isEmpty ? "disabled" : ""}>${iconMarkup("chevron")}</button>
    </li>`;
  }

  function itemRowMarkup(category, item) {
    const detail = itemDetail(item);

    let tile = `<span class="category-icon is-small ${category.tint}">${iconMarkup(category.icon)}</span>`;
    if (item.appColour) {
      tile = `<span class="app-tile" style="background:${item.appColour}" aria-hidden="true">${escapeHtml(item.name[0])}</span>`;
    }

    let control = `<input type="checkbox" data-key="${item.key}" aria-label="${escapeHtml(item.name)}" ${item.ticked ? "checked" : ""}>`;
    if (item.appIsOpen) {
      control = `<svg class="row-lock" aria-hidden="true"><use href="#i-lock"/></svg>`;
    }

    const ageLine = detail.isWarning ? `<small>${formatAge(item.age)}</small>` : "";

    return `<li class="row child">
      ${control}
      ${tile}
      <span class="row-text"><span class="row-title">${escapeHtml(item.name)}</span><span class="row-detail${detail.isWarning ? " warn" : ""}">${escapeHtml(detail.text)}</span></span>
      <span class="row-size">${formatBytes(item.size)}${ageLine}</span>
    </li>`;
  }

  function rowsMarkup() {
    const largestSize = Math.max(...categories.map(categorySize), 1);
    const rows = [];

    for (const category of categories) {
      if (!category.shown) {
        continue;
      }

      rows.push(categoryRowMarkup(category, largestSize));

      if (category.expanded) {
        for (const item of category.items) {
          rows.push(itemRowMarkup(category, item));
        }
      }
    }

    return `<div class="panel-section" style="padding:4px 0"><ul class="rows" aria-label="What can go">${rows.join("")}</ul></div>`;
  }

  function busiestAppsMarkup() {
    const apps = BUSIEST_APPS[busiestBy];

    const rows = apps.map(([name, colour, use]) => {
      const useText = busiestBy === "cpu" ? `${use} %` : formatBytes(use);
      return `<li><span class="app-tile" style="background:${colour}" aria-hidden="true">${name[0]}</span><span>${name}</span><span class="app-use">${useText}</span></li>`;
    });

    return `<div class="panel-section">
      <div class="section-head">Busiest apps
        <span class="toggle" role="group" aria-label="Sort by">
          <button type="button" data-mode="memory" aria-pressed="${busiestBy === "memory"}">Memory</button>
          <button type="button" data-mode="cpu" aria-pressed="${busiestBy === "cpu"}">CPU</button>
        </span>
      </div>
      <ul class="app-rows">${rows.join("")}</ul>
    </div>`;
  }

  function cleaningMarkup() {
    const percentDone = cleanup.totalBytes > 0 ? (cleanup.freedBytes / cleanup.totalBytes) * 100 : 0;

    let status = "Starting…";
    if (cleanup.stopping) {
      status = "Stopping…";
    } else if (cleanup.currentName) {
      status = `Removing ${escapeHtml(cleanup.currentName)}`;
    }

    return `<div class="panel-section" aria-live="polite">
      <div><b>${status}</b></div>
      <div class="progress"><i style="width:${percentDone}%"></i></div>
      <div class="muted-text">${formatBytes(cleanup.freedBytes)} of ${formatBytes(cleanup.totalBytes)} freed</div>
      <button type="button" class="panel-button panel-button-wide" data-act="stop" ${cleanup.stopping ? "disabled" : ""}>Stop</button>
      <p class="muted-text stop-note">Stop leaves everything not yet reached as it is.</p>
    </div>`;
  }

  function resultMarkup() {
    const lines = [`<p>macOS now shows ${formatBytes(freeSpace)} free, ${formatBytes(cleanup.deletedBytes)} more than before.</p>`];

    if (cleanup.trashedCount > 0) {
      lines.push(`<p>${plural(cleanup.trashedCount, "item")} (${formatBytes(cleanup.trashedBytes)}) went to the Trash: empty it to get that space, or put them back from there.</p>`);
    }

    const openItems = categories.flatMap((category) => category.items.filter((item) => item.appIsOpen));
    if (openItems.length > 0) {
      const openNames = joinNames(openItems.map((item) => item.name));
      const openSize = openItems.reduce((total, item) => total + item.size, 0);
      lines.push(`<p>Quitting ${openNames} would free ${formatBytes(openSize)} more: quit, then scan again.</p>`);
    }

    if (cleanup.stopped) {
      lines.push(`<p class="muted-text">You stopped the clean-up: everything not reached is still there.</p>`);
    }

    const cleanedCategories = cleanup.perCategory.filter((entry) => entry.count > 0);
    const rows = cleanedCategories.map((entry) => `<li class="row">
      <span class="category-icon ${entry.category.tint}">${iconMarkup(entry.category.icon)}</span>
      <span class="row-text"><span class="row-title">${entry.category.name}</span><span class="row-detail">${plural(entry.count, "item")}${entry.category.toTrash ? " · to Trash" : ""}</span></span>
      <span class="row-size">${formatBytes(entry.bytes)}</span>
    </li>`);

    return `<div class="panel-section" aria-live="polite">
      <div class="result-head"><svg aria-hidden="true"><use href="#i-check"/></svg>Freed ${formatBytes(cleanup.deletedBytes)}</div>
      <ul class="rows result-rows">${rows.join("")}</ul>
      <div class="result-lines">${lines.join("")}</div>
      <button type="button" class="panel-button panel-button-primary panel-button-wide" data-act="done">Done</button>
    </div>`;
  }

  function footerMarkup() {
    const minutesSinceScan = Math.floor((Date.now() - scannedAt) / 60000);

    let status = "Scanned just now";
    if (phase === "scanning") {
      status = "Scanning…";
    } else if (minutesSinceScan >= 1) {
      status = `Scanned ${formatAge(minutesSinceScan * MINUTE)}`;
    }

    return `<div class="panel-footer"><span class="panel-footer-status">${status}</span>
      <button type="button" class="panel-link-button" data-act="scan" ${phase === "list" ? "" : "disabled"}>Scan Again <kbd>${shortcutKey}R</kbd></button>
      <button type="button" class="panel-link-button" data-act="quit">Quit <kbd>${shortcutKey}Q</kbd></button></div>`;
  }

  function phaseMarkup() {
    if (phase === "cleaning") {
      return cleaningMarkup();
    }
    if (phase === "done") {
      return resultMarkup();
    }
    return rowsMarkup();
  }

  function rememberFocus() {
    const active = document.activeElement;
    if (!panel.contains(active)) {
      return false;
    }

    const data = active.dataset;
    focusedKey = data.key || data.open || data.act || data.mode || null;
    return true;
  }

  function restoreFocus() {
    if (!focusedKey || panel.contains(document.activeElement)) {
      return;
    }

    const selector = ["key", "open", "act", "mode"].map((name) => `[data-${name}="${focusedKey}"]`).join(",");
    const element = panel.querySelector(selector);
    if (element && !element.disabled) {
      element.focus({ preventScroll: true });
    }
  }

  function markMixedTicks() {
    for (const category of categories) {
      const box = panel.querySelector(`input[data-key="${category.id}"]`);
      if (box) {
        box.indeterminate = tickState(category) === "some";
      }
    }
  }

  function draw() {
    const hadFocus = rememberFocus();

    const header = `<div class="panel-header">${iconMarkup("laptop")}<span>MacBook Air</span></div>`;
    const gauges = `<div class="panel-section gauges">
      ${gaugeMarkup("memory", "Memory", gaugeValues.memory, "#3b7de8")}
      ${gaugeMarkup("cpu", "CPU", gaugeValues.cpu, "#2fb99c")}
      ${gaugeMarkup("gpu", "GPU", gaugeValues.gpu, "#2fb99c")}
    </div>`;
    panelScroll.innerHTML = header + gauges + figuresMarkup() + phaseMarkup() + busiestAppsMarkup();

    const previousFooter = panel.querySelector(".panel-footer");
    if (previousFooter) {
      previousFooter.remove();
    }
    panel.insertAdjacentHTML("beforeend", footerMarkup());

    markMixedTicks();
    byId("menubar-free").textContent = formatBytes(freeSpace);
    menubarItem.setAttribute("aria-label", `Swab, ${formatBytes(freeSpace)} free`);

    if (hadFocus) {
      restoreFocus();
    }
  }

  function drift(value, lowest, highest, step) {
    const moved = value + (Math.random() - 0.5) * step;
    return Math.min(highest, Math.max(lowest, moved));
  }

  function updateGauges() {
    if (panel.hidden || document.hidden || prefersReducedMotion) {
      return;
    }

    gaugeValues = {
      memory: drift(gaugeValues.memory, 52, 74, 5),
      cpu: drift(gaugeValues.cpu, 4, 38, 10),
      gpu: drift(gaugeValues.gpu, 1, 22, 6),
    };

    for (const [id, percent] of Object.entries(gaugeValues)) {
      const gauge = byId(`gauge-${id}`);
      if (!gauge) {
        continue;
      }

      gauge.querySelector(".gauge-value").setAttribute("stroke-dashoffset", GAUGE_ARC_LENGTH * (1 - percent / 100));
      gauge.querySelector(".gauge-number span").textContent = Math.round(percent);

      const detail = gauge.querySelector(".gauge-detail");
      if (detail) {
        detail.textContent = memoryDetail(percent);
      }
    }
  }

  function focusFirstRow() {
    const firstBox = panelScroll.querySelector(".rows input:not([disabled])");
    const target = firstBox || panelScroll;
    target.focus({ preventScroll: true });
  }

  function scan() {
    phase = "scanning";
    for (const category of categories) {
      category.shown = false;
      category.expanded = false;
    }
    draw();

    const stepDelay = prefersReducedMotion ? 0 : 140;
    let revealed = 0;

    const revealNext = () => {
      if (revealed < categories.length) {
        categories[revealed].shown = true;
        revealed++;
        draw();
        setTimeout(revealNext, stepDelay);
        return;
      }

      phase = "list";
      scannedAt = Date.now();
      draw();

      if (document.activeElement === panelScroll) {
        focusFirstRow();
      }
    };

    setTimeout(revealNext, prefersReducedMotion ? 0 : 250);
  }

  function placePanel() {
    if (!desktopLayout.matches) {
      panel.style.right = "";
      return;
    }

    const desktopBox = desktop.getBoundingClientRect();
    const itemBox = menubarItem.getBoundingClientRect();
    const itemCentre = itemBox.left + itemBox.width / 2;
    const right = desktopBox.right - itemCentre - panel.offsetWidth / 2;
    panel.style.right = `${Math.max(8, right || 8)}px`;
  }

  function openPanel() {
    panel.hidden = false;
    desktop.classList.add("opened");
    menubarItem.setAttribute("aria-expanded", "true");

    if (scanDone) {
      draw();
    } else {
      scanDone = true;
      scan();
    }

    placePanel();
    panelScroll.scrollTop = 0;
    focusFirstRow();
  }

  function closePanel() {
    const busy = phase === "cleaning" || !dialog.hidden;
    if (busy) {
      return;
    }

    panel.hidden = true;
    menubarItem.setAttribute("aria-expanded", "false");
    menubarItem.focus({ preventScroll: true });
  }

  function togglePanel() {
    if (panel.hidden) {
      openPanel();
    } else {
      closePanel();
    }
  }

  function openConfirmation() {
    const ready = readyToGo();
    if (phase !== "list" || ready === 0) {
      return;
    }

    let deletedCount = 0;
    let trashedCount = 0;
    for (const category of categories) {
      for (const item of cleanableItems(category)) {
        if (!item.ticked) {
          continue;
        }
        if (category.toTrash) {
          trashedCount++;
        } else {
          deletedCount++;
        }
      }
    }

    const sentences = [];
    if (deletedCount > 0) {
      sentences.push(`${plural(deletedCount, "item")} will be deleted permanently and cannot be recovered.`);
    }
    if (trashedCount > 0) {
      sentences.push(`${plural(trashedCount, "item")} will be moved to the Trash.`);
    }

    byId("dialog-title").textContent = `Clean up ${formatBytes(ready)}?`;
    byId("dialog-text").textContent = sentences.join(" ");

    elementBeforeDialog = document.activeElement;
    veil.hidden = false;
    dialog.hidden = false;
    panelScroll.inert = true;
    byId("dialog-cancel").focus({ preventScroll: true });
  }

  function closeConfirmation() {
    veil.hidden = true;
    dialog.hidden = true;
    panelScroll.inert = false;

    if (elementBeforeDialog && panel.contains(elementBeforeDialog)) {
      elementBeforeDialog.focus({ preventScroll: true });
    }
  }

  function finishCleanup() {
    phase = "done";
    byId("demo-reset").hidden = false;
    draw();
    panelScroll.scrollTop = 0;

    const doneButton = panel.querySelector('[data-act="done"]');
    if (doneButton) {
      doneButton.focus({ preventScroll: true });
    }
  }

  function removeOne(queue, stepDelay) {
    if (cleanup.stopping) {
      cleanup.stopped = true;
      finishCleanup();
      return;
    }

    const next = queue.shift();
    if (!next) {
      finishCleanup();
      return;
    }

    const { category, item } = next;
    cleanup.currentName = item.name;
    cleanup.freedBytes += item.size;

    const entry = cleanup.perCategory.find((candidate) => candidate.category === category);
    entry.count++;
    entry.bytes += item.size;

    if (category.toTrash) {
      cleanup.trashedBytes += item.size;
      cleanup.trashedCount++;
    } else {
      cleanup.deletedBytes += item.size;
      freeSpace += item.size;
    }

    category.items = category.items.filter((candidate) => candidate !== item);
    draw();
    setTimeout(() => removeOne(queue, stepDelay), stepDelay);
  }

  function startCleanup() {
    closeConfirmation();

    const queue = [];
    for (const category of categories) {
      for (const item of cleanableItems(category)) {
        if (item.ticked) {
          queue.push({ category, item });
        }
      }
    }

    cleanup = {
      totalBytes: queue.reduce((total, entry) => total + entry.item.size, 0),
      freedBytes: 0,
      deletedBytes: 0,
      trashedBytes: 0,
      trashedCount: 0,
      perCategory: categories.map((category) => ({ category, count: 0, bytes: 0 })),
      currentName: null,
      stopping: false,
      stopped: false,
    };

    phase = "cleaning";
    draw();
    panelScroll.scrollTop = 0;
    panel.querySelector('[data-act="stop"]').focus({ preventScroll: true });

    const stepDelay = prefersReducedMotion ? 120 : Math.max(140, 3400 / queue.length);
    setTimeout(() => removeOne(queue, stepDelay), stepDelay);
  }

  function setTick(key, ticked) {
    const category = categories.find((candidate) => candidate.id === key);

    if (category) {
      for (const item of cleanableItems(category)) {
        item.ticked = ticked;
      }
    } else {
      for (const candidate of categories) {
        for (const item of candidate.items) {
          if (item.key === key) {
            item.ticked = ticked;
          }
        }
      }
    }

    draw();
  }

  function handlePanelButton(button) {
    if (button.dataset.open) {
      const category = categories.find((candidate) => candidate.id === button.dataset.open);
      category.expanded = !category.expanded;
      draw();
      return;
    }

    if (button.dataset.mode) {
      busiestBy = button.dataset.mode;
      draw();
      return;
    }

    if (button.id === "dialog-cancel") {
      closeConfirmation();
      return;
    }

    if (button.id === "dialog-clean") {
      startCleanup();
      return;
    }

    const action = button.dataset.act;
    if (action === "clean") {
      openConfirmation();
    } else if (action === "stop") {
      cleanup.stopping = true;
      draw();
    } else if (action === "done") {
      phase = "list";
      cleanup = null;
      scannedAt = Date.now();
      draw();
      focusFirstRow();
    } else if (action === "scan") {
      scan();
    } else if (action === "quit") {
      closePanel();
    }
  }

  function keepRowInView(row) {
    const rowBox = row.getBoundingClientRect();
    const viewBox = panelScroll.getBoundingClientRect();

    if (rowBox.top < viewBox.top) {
      panelScroll.scrollTop -= viewBox.top - rowBox.top;
    } else if (rowBox.bottom > viewBox.bottom) {
      panelScroll.scrollTop += rowBox.bottom - viewBox.bottom;
    }
  }

  function handleDialogKey(event, withCommand) {
    const cancels = event.key === "Enter" || event.key === "Escape";

    if (cancels) {
      event.preventDefault();
      closeConfirmation();
    } else if (withCommand && event.key === "Backspace") {
      event.preventDefault();
      startCleanup();
    } else if (event.key === "Tab") {
      event.preventDefault();
      const cancelButton = byId("dialog-cancel");
      const other = document.activeElement === cancelButton ? byId("dialog-clean") : cancelButton;
      other.focus({ preventScroll: true });
    }
  }

  function handleRowKey(event) {
    const target = event.target;
    const boxes = [...panel.querySelectorAll(".rows input[type=checkbox]")];
    const position = boxes.indexOf(target);
    const key = target.dataset.key || target.dataset.open;
    const ownCategory = categories.find((category) => category.id === key);
    const parentCategory = ownCategory || categories.find((category) => category.items.some((item) => item.key === key));

    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();

      const step = event.key === "ArrowDown" ? 1 : -1;
      const nextPosition = Math.min(boxes.length - 1, Math.max(0, position + step));
      const nextBox = boxes[nextPosition];
      if (nextBox) {
        nextBox.focus({ preventScroll: true });
        keepRowInView(nextBox.closest(".row"));
      }
      return;
    }

    const opens = event.key === "ArrowRight" || event.key === "Enter";
    if (opens && ownCategory) {
      event.preventDefault();
      ownCategory.expanded = true;
      draw();
      return;
    }

    if (event.key === "ArrowLeft" && parentCategory) {
      event.preventDefault();
      parentCategory.expanded = false;
      focusedKey = parentCategory.id;
      draw();

      const categoryBox = panel.querySelector(`input[data-key="${parentCategory.id}"]`);
      if (categoryBox) {
        categoryBox.focus({ preventScroll: true });
      }
    }
  }

  function handlePanelKey(event) {
    const withCommand = event.metaKey || event.ctrlKey;

    if (!dialog.hidden) {
      handleDialogKey(event, withCommand);
      return;
    }

    const key = event.key.toLowerCase();
    if (withCommand && event.key === "Backspace") {
      event.preventDefault();
      openConfirmation();
      return;
    }
    if (withCommand && key === "r") {
      event.preventDefault();
      if (phase === "list") {
        scan();
      }
      return;
    }
    if ((withCommand && key === "q") || event.key === "Escape") {
      event.preventDefault();
      closePanel();
      return;
    }

    const arrowVertical = event.key === "ArrowDown" || event.key === "ArrowUp";
    if (event.target === panelScroll && arrowVertical) {
      event.preventDefault();
      focusFirstRow();
      return;
    }

    const onRowControl = event.target instanceof HTMLInputElement || event.target.dataset.open;
    if (onRowControl) {
      handleRowKey(event);
    }
  }

  function closeOpenMenus(event) {
    for (const menu of document.querySelectorAll("details[open]")) {
      if (!menu.contains(event.target)) {
        menu.open = false;
      }
    }
  }

  function closePanelOnOutsideClick(event) {
    const insidePanel = panel.contains(event.target);
    const onItem = menubarItem.contains(event.target);
    const onOpener = event.target.closest("#notification-open, #dock-swab");

    if (!panel.hidden && !insidePanel && !onItem && !onOpener) {
      closePanel();
    }
  }

  function showClock() {
    if (!clock) {
      return;
    }

    const now = new Date();
    const language = document.documentElement.lang || "en";
    const day = now.toLocaleDateString(language, { weekday: "short", day: "numeric", month: "short" });
    const time = now.toLocaleTimeString(language, { hour: "numeric", minute: "2-digit" });
    clock.textContent = `${day.replace(/,/g, "")} ${time}`;
    clock.dateTime = now.toISOString();
  }

  function resetDemo() {
    startFresh();
    byId("demo-reset").hidden = true;
    scanDone = true;

    if (panel.hidden) {
      openPanel();
    } else {
      draw();
    }
  }

  startFresh();
  showClock();
  setInterval(showClock, 15000);
  setInterval(updateGauges, 2000);

  addEventListener("resize", placePanel);
  document.addEventListener("pointerdown", closeOpenMenus);
  document.addEventListener("pointerdown", closePanelOnOutsideClick);
  document.addEventListener("swab-language", showClock);

  menubarItem.addEventListener("click", togglePanel);
  menubarItem.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && !panel.hidden) {
      event.preventDefault();
      closePanel();
    }
  });

  for (const opener of [byId("notification-open"), byId("dock-swab")]) {
    if (opener) {
      opener.addEventListener("click", openPanel);
    }
  }

  panel.addEventListener("change", (event) => {
    if (event.target.dataset.key) {
      setTick(event.target.dataset.key, event.target.checked);
    }
  });

  panel.addEventListener("click", (event) => {
    const button = event.target.closest("button");
    if (button && !button.disabled) {
      handlePanelButton(button);
    }
  });

  panel.addEventListener("keydown", handlePanelKey);
  byId("demo-reset").addEventListener("click", resetDemo);
})();
