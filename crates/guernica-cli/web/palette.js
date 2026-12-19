/* ==========================================================================
   GUERNICA // command palette
   Cmd+K on a Mac, Ctrl+K everywhere else. Commands act on this document
   only: jump to a section, drive the lattice filter, copy the payload that
   the page was rendered from, print it, or kill the CRT grain.
   ========================================================================== */

(function () {
  "use strict";

  var payload = document.getElementById("debt-report");
  if (!payload) return;

  var open = false;
  var active = 0;
  var results = [];
  var toastTimer = null;

  function h(tag, cls, text) {
    var node = document.createElement(tag);
    if (cls) node.className = cls;
    if (text !== undefined && text !== null) node.textContent = text;
    return node;
  }

  function reducedMotion() {
    return (
      window.matchMedia &&
      window.matchMedia("(prefers-reduced-motion: reduce)").matches
    );
  }

  function goto(id) {
    return function () {
      var target = document.getElementById(id);
      if (!target) return "section not found";
      target.scrollIntoView({
        block: "start",
        behavior: reducedMotion() ? "auto" : "smooth"
      });
      return "jumped to " + id.replace(/^sec-/, "");
    };
  }

  function setFilter(value) {
    return function () {
      var input = document.querySelector(".lat-filter__input");
      if (!input) return "no lattice on this report";
      input.value = value;
      input.dispatchEvent(new Event("input", { bubbles: true }));
      var target = document.getElementById("sec-lattice") || document.getElementById("lattice");
      if (target) {
        target.scrollIntoView({
          block: "start",
          behavior: reducedMotion() ? "auto" : "smooth"
        });
      }
      return value ? "lattice filtered to " + value : "lattice filter cleared";
    };
  }

  function copyPayload() {
    return function () {
      var text = payload.textContent || "";
      function done(ok) {
        toast(ok ? "report JSON copied" : "clipboard unavailable in this browser");
      }
      if (navigator.clipboard && navigator.clipboard.writeText) {
        navigator.clipboard.writeText(text).then(
          function () {
            done(true);
          },
          function () {
            done(false);
          }
        );
        return "copying...";
      }
      done(false);
      return "clipboard unavailable";
    };
  }

  // Every command is a literal written here, never assembled from report
  // data, so nothing scanned out of a repository can become a menu entry.
  var COMMANDS = [
    { hint: "go", title: "Exposure", meta: "01", run: goto("sec-exposure") },
    { hint: "go", title: "Oracle gate", meta: "02", run: goto("sec-gate") },
    { hint: "go", title: "Horizon race", meta: "03", run: goto("sec-horizon") },
    { hint: "go", title: "Cipher lattice", meta: "04", run: goto("sec-lattice") },
    { hint: "go", title: "Asset ledger", meta: "05", run: goto("sec-ledger") },
    { hint: "go", title: "Unscored assets", meta: "06", run: goto("sec-unscored") },
    { hint: "go", title: "About this report", meta: "end", run: goto("sec-foot") },
    {
      hint: "filter",
      title: "Show only exposed assets",
      meta: "lattice",
      run: setFilter("exposed")
    },
    {
      hint: "filter",
      title: "Show only assets within the window",
      meta: "lattice",
      run: setFilter("within z")
    },
    {
      hint: "filter",
      title: "Show only unscored assets",
      meta: "lattice",
      run: setFilter("no verdict")
    },
    { hint: "filter", title: "Clear the lattice filter", meta: "lattice", run: setFilter("") },
    { hint: "report", title: "Copy report JSON", meta: "clipboard", run: copyPayload },
    { hint: "report", title: "Print or save as PDF", meta: "print", run: function () { window.print(); return "print dialog opened"; } },
    {
      hint: "view",
      title: "Toggle CRT scanlines",
      meta: "display",
      run: function () {
        var layer = document.querySelector(".scanlines");
        if (!layer) return "no scanline layer";
        var hidden = layer.style.display === "none";
        layer.style.display = hidden ? "" : "none";
        return hidden ? "scanlines on" : "scanlines off";
      }
    }
  ];

  /* --- Fuzzy match -------------------------------------------------------- */

  function match(query, text) {
    var q = query.toLowerCase();
    var t = text.toLowerCase();
    if (!q) return { score: 1, pos: [] };
    var pos = [];
    var qi = 0;
    var streak = 0;
    var score = 0;
    for (var ti = 0; ti < t.length && qi < q.length; ti++) {
      if (t.charAt(ti) === q.charAt(qi)) {
        pos.push(ti);
        streak += 1;
        score += streak;
        // A hit right after a separator is worth far more than one buried
        // mid-word: "cl" should find "Clear", not "catalyst".
        if (ti === 0 || " -:/(".indexOf(t.charAt(ti - 1)) >= 0) score += 8;
        qi += 1;
      } else {
        streak = 0;
      }
    }
    if (qi < q.length) return null;
    return { score: score, pos: pos };
  }

  function search(query) {
    var scored = [];
    COMMANDS.forEach(function (cmd) {
      var haystack = cmd.title + " " + cmd.hint + " " + cmd.meta;
      var m = match(query, haystack);
      if (m) scored.push({ cmd: cmd, score: m.score, pos: m.pos });
    });
    scored.sort(function (a, b) {
      return b.score - a.score;
    });
    return scored;
  }

  function titleWithMarks(title, pos) {
    var set = {};
    pos.forEach(function (p) {
      set[p] = true;
    });
    var frag = document.createDocumentFragment();
    var buf = "";
    for (var i = 0; i < title.length; i++) {
      if (set[i]) {
        if (buf) {
          frag.appendChild(document.createTextNode(buf));
          buf = "";
        }
        var mark = document.createElement("mark");
        mark.textContent = title.charAt(i);
        frag.appendChild(mark);
      } else {
        buf += title.charAt(i);
      }
    }
    if (buf) frag.appendChild(document.createTextNode(buf));
    return frag;
  }

  /* --- DOM ---------------------------------------------------------------- */

  var overlay = h("div", "pal-overlay");
  overlay.hidden = true;
  overlay.setAttribute("role", "dialog");
  overlay.setAttribute("aria-modal", "true");
  overlay.setAttribute("aria-label", "Command palette");

  var panel = h("div", "pal-panel");
  var input = document.createElement("input");
  input.className = "pal-input";
  input.type = "text";
  input.placeholder = "type a command, a section, or an action";
  input.setAttribute("aria-label", "Search commands");
  input.setAttribute("autocomplete", "off");
  input.setAttribute("spellcheck", "false");

  var list = h("ul", "pal-list");
  list.setAttribute("role", "listbox");
  list.setAttribute("aria-label", "Commands");

  var foot = h("div", "pal-foot");
  [
    ["up / down", "move"],
    ["enter", "run"],
    ["esc", "close"]
  ].forEach(function (pair) {
    var span = h("span");
    span.appendChild(h("kbd", null, pair[0]));
    span.appendChild(document.createTextNode(pair[1]));
    foot.appendChild(span);
  });

  panel.appendChild(input);
  panel.appendChild(list);
  panel.appendChild(foot);
  overlay.appendChild(panel);
  document.body.appendChild(overlay);

  var toast = h("div", "pal-toast");
  toast.hidden = true;
  toast.setAttribute("role", "status");
  document.body.appendChild(toast);

  var trigger = h(
    "button",
    "pal-trigger",
    /Mac|iPhone|iPad|iPod/.test(navigator.platform || navigator.userAgent)
      ? "⌘K"
      : "Ctrl K"
  );
  trigger.type = "button";
  trigger.setAttribute("aria-haspopup", "dialog");
  trigger.setAttribute("aria-label", "Open command palette");
  document.body.appendChild(trigger);

  function showToast(message) {
    toast.textContent = message;
    toast.hidden = false;
    if (toastTimer) window.clearTimeout(toastTimer);
    toastTimer = window.setTimeout(function () {
      toast.hidden = true;
    }, 2400);
  }

  /* --- Render ------------------------------------------------------------- */

  function render() {
    results = search(input.value.trim());
    while (list.firstChild) list.removeChild(list.firstChild);

    if (!results.length) {
      list.appendChild(h("li", "pal-none", "no command matches"));
      return;
    }
    if (active >= results.length) active = results.length - 1;
    if (active < 0) active = 0;

    results.forEach(function (r, i) {
      var li = h("li", "pal-item" + (i === active ? " pal-item--on" : ""));
      li.setAttribute("role", "option");
      li.setAttribute("aria-selected", i === active ? "true" : "false");
      li.appendChild(h("span", "pal-item__hint", r.cmd.hint));
      var title = h("span", "pal-item__title");
      title.appendChild(titleWithMarks(r.cmd.title, r.pos));
      li.appendChild(title);
      li.appendChild(h("span", "pal-item__meta", r.cmd.meta));
      li.addEventListener("mouseenter", function () {
        active = i;
        syncActive();
      });
      li.addEventListener("click", function () {
        run(i);
      });
      list.appendChild(li);
    });
  }

  function syncActive() {
    var items = list.querySelectorAll(".pal-item");
    for (var i = 0; i < items.length; i++) {
      var on = i === active;
      items[i].classList.toggle("pal-item--on", on);
      items[i].setAttribute("aria-selected", on ? "true" : "false");
      if (on && items[i].scrollIntoView) {
        items[i].scrollIntoView({ block: "nearest" });
      }
    }
  }

  function run(index) {
    var r = results[index];
    if (!r) return;
    var message = r.cmd.run();
    close();
    if (message) showToast(message);
  }

  /* --- Open and close ----------------------------------------------------- */

  function show() {
    open = true;
    overlay.hidden = false;
    input.value = "";
    active = 0;
    render();
    input.focus();
  }

  function close() {
    open = false;
    overlay.hidden = true;
    trigger.focus();
  }

  trigger.addEventListener("click", show);

  overlay.addEventListener("mousedown", function (e) {
    if (e.target === overlay) close();
  });

  input.addEventListener("input", function () {
    active = 0;
    render();
  });

  input.addEventListener("keydown", function (e) {
    if (e.key === "ArrowDown") {
      e.preventDefault();
      if (results.length) {
        active = (active + 1) % results.length;
        syncActive();
      }
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      if (results.length) {
        active = (active - 1 + results.length) % results.length;
        syncActive();
      }
    } else if (e.key === "Enter") {
      e.preventDefault();
      run(active);
    } else if (e.key === "Escape") {
      e.preventDefault();
      close();
    }
  });

  document.addEventListener("keydown", function (e) {
    var key = (e.key || "").toLowerCase();
    if ((key === "k" && (e.metaKey || e.ctrlKey)) || (key === "/" && (e.metaKey || e.ctrlKey))) {
      e.preventDefault();
      if (open) close();
      else show();
      return;
    }
    if (open && key === "escape") {
      e.preventDefault();
      close();
    }
  });

  // Focus trap: while the palette is open, Tab must not wander into the
  // report behind the overlay.
  overlay.addEventListener("keydown", function (e) {
    if (e.key !== "Tab" || !open) return;
    e.preventDefault();
    input.focus();
  });
})();
