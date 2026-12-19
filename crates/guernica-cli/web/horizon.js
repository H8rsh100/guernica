/* ==========================================================================
   GUERNICA // the Mosca horizon race
   Draws X + Y as a runner on a track and Z as a wall. Where the runner
   stops relative to the wall is the whole verdict.

   Two rules this file obeys:
     1. It builds DOM through createElementNS and textContent, never innerHTML,
        so a repository path cannot become markup.
     2. An asset with no X gets a dashed track and the words "no X", not a
        bar of guessed length. Absence is drawn as absence.
   ========================================================================== */

(function () {
  "use strict";

  var NS = "http://www.w3.org/2000/svg";
  var WIDTH = 1000;
  // Wide enough that a 36-character monospace label at 12px still fits
  // left of the track: 36 * ~7.2px = 259px, and 280 - 14 = 266px of room.
  var MARGIN_LEFT = 280;
  var MARGIN_RIGHT = 76;
  var MARGIN_TOP = 38;
  var ROW_H = 34;
  var AXIS_DROP = 12;
  var AXIS_LABEL = 26;
  var LABEL_MAX = 36;

  function el(name, attrs, text) {
    var node = document.createElementNS(NS, name);
    for (var key in attrs) {
      if (Object.prototype.hasOwnProperty.call(attrs, key)) {
        node.setAttribute(key, attrs[key]);
      }
    }
    if (text !== undefined && text !== null) {
      node.textContent = text;
    }
    return node;
  }

  /** Whole years print whole; fractions keep up to 4 decimals, trimmed. */
  function fmt(v) {
    if (!isFinite(v)) return "?";
    if (Math.abs(v - Math.round(v)) < 1e-9) return String(Math.round(v));
    return v
      .toFixed(4)
      .replace(/0+$/, "")
      .replace(/\.$/, "");
  }

  function shorten(s, max) {
    return s.length > max ? s.slice(0, max - 1) + "\u2026" : s;
  }

  /** Round up to 1, 2, 2.5, 5 or 10 times a power of ten, so the axis reads
      0 / 2.5 / 5 / 7.5 / 10 instead of 0 / 2.2398 / 4.4796 / ... */
  function niceCeil(v) {
    if (!(v > 0)) return 1;
    var exp = Math.pow(10, Math.floor(Math.log(v) / Math.LN10));
    var f = v / exp;
    var n = f <= 1 ? 1 : f <= 2 ? 2 : f <= 2.5 ? 2.5 : f <= 5 ? 5 : 10;
    return n * exp;
  }

  function note(text) {
    var div = document.createElement("div");
    div.className = "horizon__empty";
    div.textContent = text;
    return div;
  }

  var payload = document.getElementById("debt-report");
  var host = document.getElementById("horizon");
  if (!payload || !host) return;

  var report;
  try {
    report = JSON.parse(payload.textContent);
  } catch (err) {
    // A report we cannot parse must not produce a chart that looks like one.
    host.appendChild(note("report payload could not be parsed"));
    return;
  }

  var assets = (report && report.assets) || [];
  var migration = Number(report.migration_years) || 0;
  var crqc = Number(report.crqc_years) || 0;

  if (!assets.length) {
    host.appendChild(note("the scan found no crypto assets"));
    return;
  }

  var rows = assets.map(function (d) {
    var inference = d.inference || {};
    var lifetime = inference.lifetime_years;
    var verdict = d.verdict || null;
    var scored =
      verdict !== null &&
      typeof lifetime === "number" &&
      isFinite(lifetime) &&
      isFinite(verdict.margin_years);
    return {
      asset: typeof d.asset === "string" && d.asset ? d.asset : "unnamed asset",
      scored: scored,
      exposed: !!(verdict && verdict.exposed),
      breakYear: scored ? lifetime + migration : null,
      margin: verdict ? verdict.margin_years : null
    };
  });

  // Worst first: the runners that reach furthest past the wall lead.
  rows.sort(function (a, b) {
    if (a.scored !== b.scored) return a.scored ? -1 : 1;
    return (b.breakYear || 0) - (a.breakYear || 0);
  });

  // Axis ceiling: never truncate a runner, never sit exactly on the wall.
  // Rounded up to a nice step so the tick labels are readable numbers.
  var tmax = crqc;
  rows.forEach(function (r) {
    if (r.breakYear !== null && r.breakYear > tmax) tmax = r.breakYear;
  });
  if (!(tmax > 0)) tmax = 1;
  tmax = niceCeil(tmax * 1.12);

  var plotW = WIDTH - MARGIN_LEFT - MARGIN_RIGHT;
  var axisY = MARGIN_TOP + rows.length * ROW_H + AXIS_DROP;
  var height = axisY + AXIS_LABEL;

  function x(t) {
    return MARGIN_LEFT + (t / tmax) * plotW;
  }

  var svg = el("svg", {
    viewBox: "0 0 " + WIDTH + " " + height,
    role: "img",
    "aria-label":
      "Mosca horizon race: each asset runs to X plus Y years against a CRQC " +
      "wall at Z equals " +
      fmt(crqc) +
      " years"
  });

  // Hazard stripes for anything already past the wall.
  var defs = el("defs");
  var pattern = el("pattern", {
    id: "hz-hazard",
    width: 8,
    height: 8,
    patternUnits: "userSpaceOnUse",
    patternTransform: "rotate(45)"
  });
  pattern.appendChild(
    el("rect", { width: 8, height: 8, style: "fill:transparent" })
  );
  pattern.appendChild(
    el("rect", { width: 4, height: 8, style: "fill:var(--alarm)" })
  );
  defs.appendChild(pattern);
  svg.appendChild(defs);

  // The wall.
  var wallX = x(crqc);
  svg.appendChild(
    el("rect", {
      class: "hz-wall-band",
      x: wallX - 7,
      y: 22,
      width: 14,
      height: axisY - 22
    })
  );
  svg.appendChild(
    el("line", {
      class: "hz-wall",
      x1: wallX,
      y1: 22,
      x2: wallX,
      y2: axisY
    })
  );
  var wallAnchor = wallX > WIDTH - 230 ? "end" : "start";
  svg.appendChild(
    el(
      "text",
      {
        class: "hz-wall-label",
        x: wallAnchor === "end" ? wallX - 8 : wallX + 8,
        y: 15,
        "text-anchor": wallAnchor
      },
      "CRQC  Z = " + fmt(crqc) + " yr"
    )
  );

  // Axis: dashed year gridlines and labels.
  var TICKS = 4;
  for (var i = 0; i <= TICKS; i++) {
    var t = (tmax / TICKS) * i;
    var tx = x(t);
    svg.appendChild(
      el("line", {
        class: "hz-tick",
        x1: tx,
        y1: MARGIN_TOP - 6,
        x2: tx,
        y2: axisY
      })
    );
    svg.appendChild(
      el(
        "text",
        {
          class: "hz-tick-label",
          x: tx,
          y: axisY + 17,
          "text-anchor": i === 0 ? "start" : i === TICKS ? "end" : "middle"
        },
        fmt(t) + "y"
      )
    );
  }
  svg.appendChild(
    el("line", {
      class: "hz-axis",
      x1: MARGIN_LEFT,
      y1: axisY,
      x2: WIDTH - MARGIN_RIGHT,
      y2: axisY
    })
  );

  // The runners.
  rows.forEach(function (r, index) {
    var cy = MARGIN_TOP + index * ROW_H + ROW_H / 2;
    var group = el("g", { class: "hz-row" });

    group.appendChild(
      el(
        "text",
        {
          class: "hz-label hz-label--asset",
          x: MARGIN_LEFT - 14,
          y: cy + 4,
          "text-anchor": "end"
        },
        shorten(r.asset, LABEL_MAX)
      )
    );
    group.appendChild(
      el("line", {
        class: "hz-track",
        x1: MARGIN_LEFT,
        y1: cy,
        x2: WIDTH - MARGIN_RIGHT,
        y2: cy
      })
    );

    if (!r.scored) {
      // No X means no finish line we are entitled to draw.
      group.appendChild(
        el("line", {
          class: "hz-unknown",
          x1: MARGIN_LEFT,
          y1: cy,
          x2: WIDTH - MARGIN_RIGHT,
          y2: cy
        })
      );
      group.appendChild(
        el(
          "text",
          { class: "hz-value hz-value--unknown", x: MARGIN_LEFT + 6, y: cy - 7 },
          "no X: never scored"
        )
      );
      svg.appendChild(group);
      return;
    }

    var endX = x(r.breakYear);
    var barWidth = Math.max(endX - MARGIN_LEFT, 1);
    group.appendChild(
      el("rect", {
        class: r.exposed ? "hz-bar hz-bar--exposed" : "hz-bar hz-bar--safe",
        x: MARGIN_LEFT,
        y: cy - 7,
        width: barWidth,
        height: 14,
        style: "--i:" + index
      })
    );

    if (r.exposed && endX > wallX) {
      // The portion past the wall: already readable by the other side.
      group.appendChild(
        el("rect", {
          class: "hz-breach",
          x: wallX,
          y: cy - 7,
          width: endX - wallX,
          height: 14
        })
      );
    }

    var valueText = (r.exposed ? "+" : "") + fmt(r.margin) + " yr";
    var valueClass = r.exposed
      ? "hz-value hz-value--exposed"
      : "hz-value hz-value--safe";
    // Sit the number clear of the bar. A safe runner may only use the gap
    // between its own finish and the wall, so a label that would run into
    // the hazard band is lifted above the bar instead of printed over it.
    // ~7.4px is the monospace advance at 12px, with a little slack.
    var labelWidth = valueText.length * 7.4;
    var limit = r.exposed ? WIDTH - MARGIN_RIGHT : wallX - 6;
    var fitsBeside = endX + 8 + labelWidth <= limit;
    var valueAttrs = fitsBeside
      ? { class: valueClass, x: endX + 8, y: cy + 4, "text-anchor": "start" }
      : { class: valueClass, x: endX, y: cy - 12, "text-anchor": "end" };
    group.appendChild(el("text", valueAttrs, valueText));

    svg.appendChild(group);
  });

  host.appendChild(svg);
})();
