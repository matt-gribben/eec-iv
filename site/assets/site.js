// eec-iv site: menu, copy buttons, entrances, the showcase row, the speed figure and the self-test lamp.
// Every part is optional: without this script the page shows all of its content.
(function () {
  "use strict";
  var doc = document.documentElement;
  doc.classList.add("js");
  var reduce = window.matchMedia("(prefers-reduced-motion: reduce)").matches;

  // ---- menu (phones)
  var bar = document.querySelector(".bar");
  var toggle = document.querySelector(".menu-toggle");
  if (bar && toggle) {
    toggle.addEventListener("click", function () {
      var open = bar.classList.toggle("open");
      toggle.setAttribute("aria-expanded", open ? "true" : "false");
    });
  }

  // ---- copy buttons on code blocks
  document.querySelectorAll(".code").forEach(function (block) {
    var pre = block.querySelector("pre");
    if (!pre || block.querySelector(".copy")) return;
    var btn = document.createElement("button");
    btn.type = "button";
    btn.className = "copy";
    btn.textContent = "Copy";
    btn.addEventListener("click", function () {
      var text = pre.innerText.replace(/\n$/, "");
      var done = function () {
        btn.textContent = "Copied";
        btn.classList.add("done");
        setTimeout(function () { btn.textContent = "Copy"; btn.classList.remove("done"); }, 1400);
      };
      if (navigator.clipboard && navigator.clipboard.writeText) {
        navigator.clipboard.writeText(text).then(done, function () {});
      } else {
        var ta = document.createElement("textarea");
        ta.value = text; document.body.appendChild(ta); ta.select();
        try { document.execCommand("copy"); done(); } catch (e) {}
        ta.remove();
      }
    });
    block.appendChild(btn);
  });

  // ---- entrances: each section's parts rise in turn, once
  var reveals = document.querySelectorAll(".reveal");
  if ("IntersectionObserver" in window && reveals.length) {
    var io = new IntersectionObserver(function (entries) {
      entries.forEach(function (e) {
        if (e.isIntersecting) { e.target.classList.add("in"); io.unobserve(e.target); }
      });
    }, { rootMargin: "0px 0px -8% 0px", threshold: 0.08 });
    reveals.forEach(function (el) { io.observe(el); });
    // never leave content hidden: everything shows after a while whatever happens
    setTimeout(function () { reveals.forEach(function (el) { el.classList.add("in"); }); }, 4000);
  } else {
    reveals.forEach(function (el) { el.classList.add("in"); });
  }

  // ---- showcase: the centred shot is lit; drag, buttons and keys move the row
  var row = document.querySelector(".shots");
  if (row) {
    var shots = Array.prototype.slice.call(row.querySelectorAll(".shot"));
    var lit = function () {
      var mid = row.getBoundingClientRect().left + row.clientWidth / 2, best = null, bestD = Infinity;
      shots.forEach(function (s) {
        var r = s.getBoundingClientRect(), d = Math.abs(r.left + r.width / 2 - mid);
        if (d < bestD) { bestD = d; best = s; }
      });
      shots.forEach(function (s) { s.classList.toggle("lit", s === best); });
      return best;
    };
    var ticking = false;
    row.addEventListener("scroll", function () {
      if (!ticking) { ticking = true; requestAnimationFrame(function () { lit(); ticking = false; }); }
    }, { passive: true });
    window.addEventListener("resize", lit);
    lit();
    var go = function (dir) {
      var cur = lit(), i = shots.indexOf(cur) + dir;
      if (i < 0 || i >= shots.length) return;
      var target = shots[i];
      row.scrollBy({ left: target.getBoundingClientRect().left + target.offsetWidth / 2 - (row.getBoundingClientRect().left + row.clientWidth / 2), behavior: reduce ? "auto" : "smooth" });
    };
    document.querySelectorAll("[data-shots]").forEach(function (b) {
      b.addEventListener("click", function () { go(b.getAttribute("data-shots") === "next" ? 1 : -1); });
    });
    row.addEventListener("keydown", function (e) {
      if (e.key === "ArrowRight") { e.preventDefault(); go(1); }
      if (e.key === "ArrowLeft") { e.preventDefault(); go(-1); }
    });
    var down = false, startX = 0, startLeft = 0, moved = false;
    row.addEventListener("pointerdown", function (e) {
      if (e.pointerType !== "mouse") return;
      down = true; moved = false; startX = e.clientX; startLeft = row.scrollLeft;
    });
    window.addEventListener("pointermove", function (e) {
      if (!down) return;
      var dx = e.clientX - startX;
      if (Math.abs(dx) > 4) { moved = true; row.classList.add("dragging"); }
      row.scrollLeft = startLeft - dx;
    });
    window.addEventListener("pointerup", function () {
      if (!down) return;
      down = false;
      if (moved) {
        row.classList.remove("dragging");
        var c = lit();
        if (c) c.scrollIntoView({ behavior: reduce ? "auto" : "smooth", block: "nearest", inline: "center" });
      }
    });
  }

  // ---- the speed figure: emulated time / speed-up = time at the desk
  var speed = document.querySelector("[data-speed]");
  if (speed) {
    var range = speed.querySelector("input[type=range]");
    var out = speed.querySelector("output");
    var fig = speed.querySelector("[data-figure]");
    var unit = speed.querySelector("[data-unit]");
    var how = speed.querySelector("[data-how]");
    var factor = 20;
    var fmtEmu = function (m) {
      if (m < 1) return Math.round(m * 60) + " s";
      return (m % 1 ? m.toFixed(1) : m) + " min";
    };
    var update = function () {
      var minutes = parseFloat(range.value);
      var secs = minutes * 60 / factor;
      out.textContent = fmtEmu(minutes);
      var lead = speed.querySelector("[data-lead]");
      if (lead) lead.textContent = "A " + fmtEmu(minutes) + " drive takes";
      if (secs < 90) { fig.textContent = secs < 10 ? secs.toFixed(1) : Math.round(secs); unit.textContent = "seconds"; }
      else { fig.textContent = (secs / 60).toFixed(1); unit.textContent = "minutes"; }
      how.textContent = how.getAttribute(factor === 20 ? "data-bench" : "data-app");
    };
    range.addEventListener("input", update);
    speed.querySelectorAll("[data-minutes]").forEach(function (b) {
      b.addEventListener("click", function () { range.value = b.getAttribute("data-minutes"); update(); });
    });
    speed.querySelectorAll("[data-factor]").forEach(function (b) {
      b.addEventListener("click", function () {
        factor = parseFloat(b.getAttribute("data-factor"));
        speed.querySelectorAll("[data-factor]").forEach(function (o) { o.setAttribute("aria-pressed", o === b ? "true" : "false"); });
        update();
      });
    });
    update();
  }

  // ---- the self-test: play the decoded codes on the CHECK ENGINE lamp
  var st = document.querySelector("[data-selftest]");
  if (st) {
    var RESULTS = {
      clean: {
        codes: [11, 10, 11],
        req: '{"cmd":"routine","builtin":"koeo"}\n{"cmd":"codes"}',
        res: '"class":"fast","codes":[11,10,11]'
      },
      defaults: {
        codes: [22, 23, 34, 67, 79, 81, 82, 85, 87, 84, 10, 15],
        req: '{"cmd":"routine","builtin":"koeo"}\n{"cmd":"codes"}',
        res: '"class":"fast","codes":[22,23,34,67,79,81,82,85,87,84,10,15]'
      }
    };
    var TEXT = {
      10: "Separator: on-demand codes before it, memory codes after",
      11: "Pass",
      15: "ROM test failed, or KAM failed (continuous)",
      22: "MAP/BP out of self-test range",
      23: "TP out of self-test range",
      34: "EVP voltage above closed limit",
      67: "Neutral drive switch open, or A/C on during self-test",
      79: "A/C on during self-test",
      81: "Air management 1 (AM1) circuit failure",
      82: "Air management 2 (AM2) circuit failure",
      84: "EGR vacuum regulator (EVR) circuit failure",
      85: "Canister purge (CANP) circuit failure",
      87: "Fuel pump circuit failure"
    };
    var lamp = st.querySelector(".lamp");
    var count = st.querySelector(".st-count");
    var list = st.querySelector(".st-codes");
    var pulses = st.querySelector(".st-pulses");
    var reqEl = st.querySelector("[data-req]");
    var resEl = st.querySelector("[data-res]");
    var runBtn = st.querySelector("[data-run]");
    var choice = "clean", timers = [], playing = false;
    var ON = 260, OFF = 260, DIGIT_GAP = 900, CODE_GAP = 1600;

    var clear = function () { timers.forEach(clearTimeout); timers = []; lamp.classList.remove("on"); };
    var later = function (fn, t) { timers.push(setTimeout(fn, t)); };
    var digitsOf = function (c) { return c === 10 ? [1] : [Math.floor(c / 10), c % 10]; };

    var render = function () {
      var r = RESULTS[choice];
      list.innerHTML = "";
      r.codes.forEach(function (c, i) {
        var li = document.createElement("li");
        if (c === 10) li.className = "sep";
        li.innerHTML = "<b>" + c + "</b><span" + (c === 10 ? "" : ' class="dim"') + ">" + TEXT[c] + "</span>";
        li.dataset.i = i;
        list.appendChild(li);
      });
      reqEl.textContent = r.req;
      resEl.textContent = "→ " + r.res;
      pulses.innerHTML = "";
      count.textContent = "";
    };

    var drawPulses = function (code) {
      pulses.innerHTML = "";
      digitsOf(code).forEach(function (n, d) {
        if (d) { var g = document.createElement("i"); g.style.width = "18px"; pulses.appendChild(g); }
        for (var k = 0; k < n; k++) {
          var p = document.createElement("i"); p.className = "p"; p.style.width = "10px"; pulses.appendChild(p);
          if (k < n - 1) { var s = document.createElement("i"); s.style.width = "6px"; pulses.appendChild(s); }
        }
      });
      return pulses.querySelectorAll("i.p");
    };

    var play = function () {
      clear();
      render();
      playing = true;
      runBtn.textContent = "Stop";
      var codes = RESULTS[choice].codes, t = 400;
      codes.forEach(function (code, i) {
        var at = t;
        later(function () {
          list.querySelectorAll("li").forEach(function (li) { li.classList.toggle("now", +li.dataset.i === i); });
          var now = list.querySelector("li.now");
          if (now && now.scrollIntoView) list.scrollTop = now.offsetTop - list.offsetTop - 60;
          count.textContent = "";
          drawPulses(code);
        }, at);
        var digits = digitsOf(code), pIndex = 0, shown = "";
        digits.forEach(function (n, d) {
          for (var k = 0; k < n; k++) {
            (function (idx, start, digit, last) {
              later(function () {
                lamp.classList.add("on");
                var ps = pulses.querySelectorAll("i.p");
                if (ps[idx]) ps[idx].classList.add("lit");
              }, start);
              later(function () {
                lamp.classList.remove("on");
                if (last) { shown += code === 10 ? "10" : String(digit); count.textContent = shown; }
              }, start + ON);
            })(pIndex++, t, n, k === n - 1);
            t += ON + OFF;
          }
          t += d < digits.length - 1 ? DIGIT_GAP : 0;
        });
        t += CODE_GAP;
      });
      later(function () {
        playing = false; runBtn.textContent = "Run KOEO again";
        list.querySelectorAll("li").forEach(function (li) { li.classList.remove("now"); });
      }, t);
    };

    st.querySelectorAll("[data-choice]").forEach(function (b) {
      b.addEventListener("click", function () {
        choice = b.getAttribute("data-choice");
        st.querySelectorAll("[data-choice]").forEach(function (o) { o.setAttribute("aria-pressed", o === b ? "true" : "false"); });
        clear(); playing = false; runBtn.textContent = "Run KOEO";
        render();
      });
    });
    runBtn.addEventListener("click", function () {
      if (playing) { clear(); playing = false; runBtn.textContent = "Run KOEO"; return; }
      play();
    });
    render();
    // play the clean result once when the fragment is first seen
    if (!reduce && "IntersectionObserver" in window) {
      var seen = new IntersectionObserver(function (es) {
        if (es[0].isIntersecting) { seen.disconnect(); setTimeout(play, 600); }
      }, { threshold: 0.5 });
      seen.observe(st);
    }
    document.addEventListener("visibilitychange", function () {
      if (document.hidden && playing) { clear(); playing = false; runBtn.textContent = "Run KOEO"; }
    });
  }

  // ---- the cars: a slow crossfade, or the one you pick
  var cars = document.querySelector("[data-cars]");
  if (cars) {
    var pics = cars.querySelectorAll("[data-car]");
    var picks = cars.querySelectorAll("[data-car-pick]");
    var cur = 0, timer = null, held = false;
    var show = function (i) {
      cur = (i + pics.length) % pics.length;
      pics.forEach(function (p, k) { p.classList.toggle("on", k === cur); });
      picks.forEach(function (b, k) { if (k === cur) b.setAttribute("aria-current", "true"); else b.removeAttribute("aria-current"); });
    };
    var tick = function () { if (!document.hidden && !held) show(cur + 1); };
    picks.forEach(function (b, k) {
      b.addEventListener("click", function () { held = true; show(k); });
      b.addEventListener("mouseenter", function () { show(k); });
    });
    pics.forEach(function (p) { p.loading = "eager"; });
    if (!reduce) timer = setInterval(tick, 5600);
  }

  // ---- the build dialog: two ways in
  var dlg = document.querySelector("[data-build]");
  if (dlg) {
    dlg.querySelectorAll("[data-way]").forEach(function (b) {
      b.addEventListener("click", function () {
        var way = b.getAttribute("data-way");
        dlg.querySelectorAll("[data-way]").forEach(function (o) { o.setAttribute("aria-pressed", o === b ? "true" : "false"); });
        dlg.querySelectorAll("[data-pane]").forEach(function (p) { p.hidden = p.getAttribute("data-pane") !== way; });
      });
    });
  }
})();
