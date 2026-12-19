/* ==========================================================================
   GUERNICA // the cipher lattice
   A tile per asset, an inspector that shows the arithmetic, and keyboard
   control (j/k, arrows, /, esc) so the report can be read without a mouse.

   Honesty rules, carried over from the renderer:
     - Everything is built with createElement and textContent. A repository
       path is data, never markup.
     - A filtered-out tile is dimmed, not deleted, so the reader can see how
       much of the matrix the filter hid.
     - An asset with no X shows "not scored" in the inspector instead of a
       zero, because zero is a value and this is the absence of one.
   ========================================================================== */

(function () {
  "use strict";

  var payload = document.getElementById("debt-report");
  var host = document.getElementById("lattice");
  var inspector = document.getElementById("lattice-inspector");
  if (!payload || !host || !inspector) return;

  var report;
  try {
    report = JSON.parse(payload.textContent);
  } catch (err) {
    host.appendChild(note("report payload could not be parsed"));
    return;
  }

  var assets = (report && report.assets) || [];
  if (!assets.length) {
    host.appendChild(note("the scan found no crypto assets"));
    return;
  }

  // Sort worst-first, matching `push_ledger` and the horizon exactly, so
  // CELL 01 here is row 01 there. Two sections disagreeing about order
  // would make a report you cannot trust about anything.
  assets = assets.slice().sort(function (a, b) {
    function margin(d) {
      return d.verdict && isFinite(d.verdict.margin_years)
        ? d.verdict.margin_years
        : -Infinity;
    }
    return margin(b) - margin(a);
  });

  var migration = Number(report.migration_years) || 0;
  var crqc = Number(report.crqc_years) || 0;
  var cells = [];
  var selected = 0;

  function note(text) {
    var div = document.createElement("div");
    div.className = "lat-empty";
    div.textContent = text;
    return div;
  }

  function h(tag, cls, text) {
    var node = document.createElement(tag);
    if (cls) node.className = cls;
    if (text !== undefined && text !== null) node.textContent = text;
    return node;
  }

  function fmt(v) {
    if (typeof v !== "number" || !isFinite(v)) return "n/a";
    if (Math.abs(v - Math.round(v)) < 1e-9) return String(Math.round(v));
    return v
      .toFixed(4)
      .replace(/0+$/, "")
      .replace(/\.$/, "");
  }

  function pad(n) {
    return n < 10 ? "0" + n : String(n);
  }

  function statusOf(d) {
    if (!d.verdict) return "unknown";
    return d.verdict.exposed ? "exposed" : "safe";
  }

  var STATE_LABEL = {
    exposed: "exposed",
    safe: "within Z",
    unknown: "no verdict"
  };

  function glyphOf(algorithm) {
    var clean = String(algorithm || "")
      .toUpperCase()
      .replace(/[^A-Z0-9]/g, "");
    return clean.slice(0, 2) || "??";
  }

  function haystack(d) {
    var inference = d.inference || {};
    return (
      String(d.asset || "") +
      " " +
      String(d.algorithm || "") +
      " " +
      String(inference.subject || "") +
      " " +
      String(inference.evidence || "") +
      // Status is searchable too, so the palette's "show only exposed"
      // command is just this filter with the word "exposed" in it.
      " " +
      STATE_LABEL[statusOf(d)]
    ).toLowerCase();
  }

  /* --- Build the lattice -------------------------------------------------- */

  var filterWrap = h("div", "lat-filter");
  filterWrap.appendChild(h("span", "lat-filter__prompt", "/"));
  var filterInput = document.createElement("input");
  filterInput.className = "lat-filter__input";
  filterInput.type = "text";
  filterInput.placeholder = "filter by asset, algorithm or evidence";
  filterInput.setAttribute("aria-label", "Filter lattice cells");
  filterWrap.appendChild(filterInput);
  var filterCount = h("span", "lat-filter__count", assets.length + " cells");
  filterWrap.appendChild(filterCount);

  var grid = h("div", "lattice-grid");
  // No list roles here: these are real <button> elements, and wrapping them
  // in role="listitem" would strip the button semantics screen readers rely
  // on to announce that the tile is operable.

  assets.forEach(function (d, i) {
    var status = statusOf(d);
    var cell = document.createElement("button");
    cell.type = "button";
    cell.className = "lat-cell lat-cell--" + status;
    cell.setAttribute("aria-pressed", "false");
    cell.setAttribute(
      "aria-label",
      "Asset " + (i + 1) + ": " + String(d.asset || "unnamed") + ", " + STATE_LABEL[status]
    );

    cell.appendChild(h("span", "lat-cell__ix", pad(i + 1)));
    cell.appendChild(h("span", "lat-cell__glyph", glyphOf(d.algorithm)));
    cell.appendChild(h("span", "lat-cell__name", String(d.algorithm || "unknown")));
    cell.appendChild(h("span", "lat-cell__state", STATE_LABEL[status]));

    cell.addEventListener("click", function () {
      select(i, false);
    });

    grid.appendChild(cell);
    cells.push(cell);
  });

  host.appendChild(filterWrap);
  host.appendChild(grid);

  var keys = h("div", "lat-keys");
  host.appendChild(keys);
  [
    ["j / k", "move selection"],
    ["arrows", "same"],
    ["/", "focus the filter"],
    ["esc", "clear the filter"],
    ["home / end", "first and last tile"]
  ].forEach(function (pair) {
    var span = h("span");
    span.appendChild(h("kbd", null, pair[0]));
    span.appendChild(document.createTextNode(pair[1]));
    keys.appendChild(span);
  });

  /* --- Inspector ---------------------------------------------------------- */

  function fact(key, value, cls) {
    var box = h("div", "lat-fact" + (cls ? " " + cls : ""));
    box.appendChild(h("span", "lat-fact__k", key));
    box.appendChild(h("span", "lat-fact__v", value));
    return box;
  }

  function renderInspector() {
    var d = assets[selected];
    var inference = d.inference || {};
    var verdict = d.verdict || null;
    var status = statusOf(d);

    while (inspector.firstChild) inspector.removeChild(inspector.firstChild);

    var top = h("div", "lat-insp__top");
    top.appendChild(h("span", "lat-insp__ix", "CELL " + pad(selected + 1)));
    top.appendChild(
      h("h3", "lat-insp__asset", String(d.asset || "unnamed asset"))
    );
    top.appendChild(h("span", "lat-insp__algo", String(d.algorithm || "unknown")));
    top.appendChild(
      h(
        "span",
        "chip " +
          (status === "exposed"
            ? "chip--alarm"
            : status === "safe"
              ? "chip--clear"
              : "chip--unknown"),
        STATE_LABEL[status]
      )
    );
    inspector.appendChild(top);

    var facts = h("div", "lat-facts");
    var lifetime = inference.lifetime_years;
    facts.appendChild(
      fact(
        "X  data lifetime",
        typeof lifetime === "number" && isFinite(lifetime) ? fmt(lifetime) : "not scored",
        typeof lifetime === "number" && isFinite(lifetime) ? "" : "lat-fact--unknown"
      )
    );
    facts.appendChild(
      fact(
        "Y  migration",
        fmt(verdict ? verdict.inputs.migration_years : migration),
        ""
      )
    );
    facts.appendChild(
      fact("Z  CRQC arrival", fmt(verdict ? verdict.inputs.crqc_years : crqc), "")
    );
    if (verdict) {
      facts.appendChild(
        fact(
          "margin",
          (verdict.exposed ? "+" : "") + fmt(verdict.margin_years) + " yr",
          verdict.exposed ? "lat-fact--alarm" : "lat-fact--clear"
        )
      );
    } else {
      facts.appendChild(fact("margin", "not scored", "lat-fact--unknown"));
    }
    facts.appendChild(
      fact(
        "confidence",
        String(inference.confidence || "Unknown").toLowerCase(),
        inference.confidence === "Unknown" || !inference.confidence
          ? "lat-fact--unknown"
          : ""
      )
    );
    inspector.appendChild(facts);

    // The arithmetic itself, so nobody has to trust the colour.
    var calc = h("div", "lat-calc");
    if (verdict) {
      var sum =
        Number(verdict.inputs.data_lifetime_years) +
        Number(verdict.inputs.migration_years);
      calc.appendChild(document.createTextNode("X + Y = "));
      calc.appendChild(h("b", null, fmt(verdict.inputs.data_lifetime_years) + " + " + fmt(verdict.inputs.migration_years) + " = " + fmt(sum)));
      calc.appendChild(document.createTextNode("   " + (verdict.exposed ? ">" : "<=") + "   Z = "));
      calc.appendChild(h("b", null, fmt(verdict.inputs.crqc_years)));
      calc.appendChild(document.createTextNode("   "));
      calc.appendChild(
        h(
          "span",
          verdict.exposed ? "is-alarm" : "is-clear",
          verdict.exposed
            ? "exposed by " + fmt(verdict.margin_years) + " yr"
            : "clear by " + fmt(-verdict.margin_years) + " yr"
        )
      );
    } else {
      calc.appendChild(
        h(
          "span",
          "is-unknown",
          "no X was inferred, so there is nothing to compare against Z. " +
            "This cell is unscored, not safe."
        )
      );
    }
    inspector.appendChild(calc);

    var evidence = h("div", "lat-evidence");
    evidence.appendChild(h("span", "lat-evidence__k", "evidence"));
    evidence.appendChild(
      h(
        "span",
        "lat-evidence__v",
        String(inference.evidence || "no evidence recorded")
      )
    );
    inspector.appendChild(evidence);
  }

  /* --- Selection ---------------------------------------------------------- */

  function prefersReducedMotion() {
    return (
      window.matchMedia &&
      window.matchMedia("(prefers-reduced-motion: reduce)").matches
    );
  }

  function select(i, scroll) {
    if (i < 0 || i >= cells.length) return;
    if (cells[selected]) {
      cells[selected].classList.remove("lat-cell--on");
      cells[selected].setAttribute("aria-pressed", "false");
    }
    selected = i;
    cells[i].classList.add("lat-cell--on");
    cells[i].setAttribute("aria-pressed", "true");
    if (scroll) {
      cells[i].scrollIntoView({
        block: "nearest",
        behavior: prefersReducedMotion() ? "auto" : "smooth"
      });
    }
    renderInspector();
  }

  function isVisible(i) {
    return !cells[i].classList.contains("lat-cell--dim");
  }

  function move(dir) {
    var i = selected;
    for (var step = 0; step < cells.length; step++) {
      i += dir;
      if (i < 0) i = cells.length - 1;
      if (i >= cells.length) i = 0;
      if (isVisible(i)) {
        select(i, true);
        return;
      }
    }
  }

  /* --- Filter ------------------------------------------------------------- */

  function applyFilter() {
    var q = filterInput.value.trim().toLowerCase();
    var shown = 0;
    assets.forEach(function (d, i) {
      var match = !q || haystack(d).indexOf(q) !== -1;
      cells[i].classList.toggle("lat-cell--dim", !match);
      cells[i].tabIndex = match ? 0 : -1;
      if (match) shown++;
    });
    filterCount.textContent = shown + " / " + assets.length + " cells";
    // A filter that hides the selection leaves the inspector on a tile the
    // reader cannot see, so walk to the first match instead.
    if (!isVisible(selected) && shown > 0) {
      for (var i = 0; i < cells.length; i++) {
        if (isVisible(i)) {
          select(i, false);
          break;
        }
      }
    }
  }

  filterInput.addEventListener("input", applyFilter);

  /* --- Keyboard ----------------------------------------------------------- */

  document.addEventListener("keydown", function (e) {
    var target = e.target;
    var typing =
      target &&
      (target.tagName === "INPUT" ||
        target.tagName === "TEXTAREA" ||
        target.isContentEditable);

    if (e.key === "Escape" && typing) {
      // Only our own filter box owns this key. The command palette is also
      // an input, and clearing the lattice because someone dismissed the
      // palette would be a surprising side effect.
      if (target !== filterInput) return;
      filterInput.value = "";
      applyFilter();
      filterInput.blur();
      e.preventDefault();
      return;
    }
    if (typing || e.ctrlKey || e.metaKey || e.altKey) return;

    switch (e.key) {
      case "/":
        e.preventDefault();
        filterInput.focus();
        filterInput.select();
        break;
      case "j":
      case "ArrowDown":
      case "ArrowRight":
        e.preventDefault();
        move(1);
        break;
      case "k":
      case "ArrowUp":
      case "ArrowLeft":
        e.preventDefault();
        move(-1);
        break;
      case "Home":
        e.preventDefault();
        for (var first = 0; first < cells.length; first++) {
          if (isVisible(first)) {
            select(first, true);
            break;
          }
        }
        break;
      case "End":
        e.preventDefault();
        for (var last = cells.length - 1; last >= 0; last--) {
          if (isVisible(last)) {
            select(last, true);
            break;
          }
        }
        break;
      default:
        break;
    }
  });

  /* --- Start on the worst cell -------------------------------------------- */

  applyFilter();
  select(0, false);
})();
