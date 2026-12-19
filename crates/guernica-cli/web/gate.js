/* ==========================================================================
   GUERNICA // the oracle gate
   Draws the two gates every asset must pass, and where each asset actually
   leaves the circuit.

     ALL ASSETS -> [ GATE 1: is there an X? ] --no--> BLOCKED
                         |
                        yes
                         v
                   [ GATE 2: X + Y <= Z? ] --yes--> WITHIN Z
                         |
                        no
                         v
                      EXPOSED

   Nothing here is asserted: the counts come from the same payload the rest
   of the page renders, so the circuit cannot claim a different answer than
   the table underneath it.
   ========================================================================== */

(function () {
  "use strict";

  var NS = "http://www.w3.org/2000/svg";
  var WIDTH = 1000;
  var HEIGHT = 356;

  // Fixed coordinates, chosen so the wires stay orthogonal and readable.
  var SRC = { x: 24, y: 138, w: 132, h: 62 };
  var G1 = { x: 214, y: 136, w: 176, h: 66 };
  var G2 = { x: 524, y: 136, w: 184, h: 66 };
  var OUT = { x: 838, w: 140, h: 62 };
  var Y_EXPOSED = 34;
  var Y_WITHIN = 138;
  var Y_BLOCKED = 268;

  function el(name, attrs, text) {
    var node = document.createElementNS(NS, name);
    for (var key in attrs) {
      if (Object.prototype.hasOwnProperty.call(attrs, key)) {
        node.setAttribute(key, attrs[key]);
      }
    }
    if (text !== undefined && text !== null) node.textContent = text;
    return node;
  }

  function note(text) {
    var div = document.createElement("div");
    div.className = "gate-empty";
    div.textContent = text;
    return div;
  }

  var payload = document.getElementById("debt-report");
  var host = document.getElementById("gate");
  if (!payload || !host) return;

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

  // The three exit rails. Every asset lands on exactly one of them, and the
  // sum of the rails must equal the source or the drawing is lying.
  var exposed = 0;
  var within = 0;
  var blocked = 0;
  assets.forEach(function (d) {
    if (!d.verdict) blocked++;
    else if (d.verdict.exposed) exposed++;
    else within++;
  });
  var total = assets.length;
  if (exposed + within + blocked !== total) {
    host.appendChild(note("counts do not reconcile; circuit withheld"));
    return;
  }

  var svg = el("svg", {
    viewBox: "0 0 " + WIDTH + " " + HEIGHT,
    role: "img",
    "aria-label":
      "Oracle gate circuit: of " +
      total +
      " assets, " +
      blocked +
      " had no inferred data lifetime and stopped at gate one, " +
      exposed +
      " failed Mosca's inequality and are exposed, and " +
      within +
      " sit within the window."
  });

  // --- Wires (drawn first so nodes sit on top) -----------------------------

  function wire(d, cls) {
    svg.appendChild(el("path", { class: "gate-wire " + cls, d: d }));
  }

  // Source -> gate 1.
  wire("M " + (SRC.x + SRC.w) + " " + (SRC.y + SRC.h / 2) + " L " + G1.x + " " + (G1.y + G1.h / 2), "");
  // Gate 1 yes -> gate 2.
  wire(
    "M " + (G1.x + G1.w) + " " + (G1.y + G1.h / 2) + " L " + G2.x + " " + (G2.y + G2.h / 2),
    "gate-wire--cool"
  );
  // Gate 1 no -> down and across to BLOCKED. Every wire terminates on a
  // terminal's vertical centre, not on its top edge.
  wire(
    "M " +
      (G1.x + G1.w) +
      " " +
      (G1.y + G1.h / 2) +
      " L 452 " +
      (G1.y + G1.h / 2) +
      " L 452 " +
      (Y_BLOCKED + OUT.h / 2) +
      " L " +
      OUT.x +
      " " +
      (Y_BLOCKED + OUT.h / 2),
    "gate-wire--dead"
  );
  // Gate 2 pass -> straight to WITHIN Z.
  wire(
    "M " +
      (G2.x + G2.w) +
      " " +
      (G2.y + G2.h / 2) +
      " L " +
      OUT.x +
      " " +
      (Y_WITHIN + OUT.h / 2),
    "gate-wire--cool"
  );
  // Gate 2 fail -> up and across to EXPOSED.
  wire(
    "M " +
      (G2.x + G2.w) +
      " " +
      (G2.y + G2.h / 2) +
      " L 774 " +
      (G2.y + G2.h / 2) +
      " L 774 " +
      (Y_EXPOSED + OUT.h / 2) +
      " L " +
      OUT.x +
      " " +
      (Y_EXPOSED + OUT.h / 2),
    "gate-wire--hot"
  );

  // Junctions where a wire splits.
  svg.appendChild(
    el("circle", { class: "gate-junction", cx: 452, cy: G1.y + G1.h / 2, r: 4 })
  );
  svg.appendChild(
    el("circle", { class: "gate-junction", cx: 774, cy: G2.y + G2.h / 2, r: 4 })
  );

  // --- Source --------------------------------------------------------------

  svg.appendChild(
    el("rect", {
      class: "gate-node",
      x: SRC.x,
      y: SRC.y,
      width: SRC.w,
      height: SRC.h
    })
  );
  svg.appendChild(
    el(
      "text",
      {
        class: "gate-node__label",
        x: SRC.x + SRC.w / 2,
        y: SRC.y + 20,
        "text-anchor": "middle"
      },
      "all assets"
    )
  );
  svg.appendChild(
    el(
      "text",
      {
        class: "gate-node__count",
        x: SRC.x + SRC.w / 2,
        y: SRC.y + 51,
        "text-anchor": "middle"
      },
      String(total)
    )
  );

  // --- Gates ---------------------------------------------------------------

  function gate(box, index, test, rule) {
    svg.appendChild(
      el("rect", {
        class: "gate-box",
        x: box.x,
        y: box.y,
        width: box.w,
        height: box.h
      })
    );
    svg.appendChild(
      el(
        "text",
        { class: "gate-box__title", x: box.x + 12, y: box.y + 18 },
        "gate " + index
      )
    );
    svg.appendChild(
      el(
        "text",
        { class: "gate-box__test", x: box.x + 12, y: box.y + 41 },
        test
      )
    );
    svg.appendChild(
      el(
        "text",
        { class: "gate-box__rule", x: box.x + 12, y: box.y + 58 },
        rule
      )
    );
  }

  gate(G1, "1", "X inferred?", "confidence > unknown");
  gate(G2, "2", "X + Y  <=  Z", "mosca inequality");

  // --- Terminals -----------------------------------------------------------

  function terminal(y, cls, label, count, sub) {
    svg.appendChild(
      el("rect", {
        class: "gate-node " + cls,
        x: OUT.x,
        y: y,
        width: OUT.w,
        height: OUT.h
      })
    );
    svg.appendChild(
      el(
        "text",
        { class: "gate-node__label", x: OUT.x + 14, y: y + 20 },
        label
      )
    );
    svg.appendChild(
      el(
        "text",
        { class: "gate-node__count", x: OUT.x + 14, y: y + 50 },
        String(count)
      )
    );
    if (sub) {
      svg.appendChild(
        el(
          "text",
          { class: "gate-branch", x: OUT.x + 54, y: y + 50 },
          sub
        )
      );
    }
  }

  terminal(Y_EXPOSED, "gate-node--alarm", "exposed", exposed, "migrate now");
  terminal(Y_WITHIN, "gate-node--clear", "within Z", within, "still safe");
  terminal(Y_BLOCKED, "gate-node--dead", "blocked", blocked, "no verdict");

  // --- Branch labels -------------------------------------------------------

  function branch(x, y, text, cls, anchor) {
    svg.appendChild(
      el(
        "text",
        { class: "gate-branch " + cls, x: x, y: y, "text-anchor": anchor || "start" },
        text
      )
    );
  }

  branch(452, G1.y + G1.h / 2 - 10, "yes", "gate-branch--cool", "middle");
  branch(464, 246, "no X: gate one blocks it", "gate-branch--dead");
  branch(G2.x + G2.w + 10, G2.y + G2.h / 2 - 10, "pass", "gate-branch--cool");
  branch(786, 112, "fail", "gate-branch--hot");

  svg.appendChild(
    el(
      "text",
      { class: "gate-caption", x: 24, y: HEIGHT - 12 },
      "agents propose  /  oracles judge  /  all or nothing"
    )
  );

  host.appendChild(svg);
})();
