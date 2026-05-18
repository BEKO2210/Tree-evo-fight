async function fetchState() {
  const r = await fetch("/api/state");
  if (!r.ok) throw new Error("state " + r.status);
  return r.json();
}

function badge(id, text) {
  const el = document.getElementById(id);
  if (el) el.textContent = text;
}

function statusClass(s) {
  return "status-" + (s || "pending");
}

function renderGenomeList(targetId, entries, opts = {}) {
  const ol = document.getElementById(targetId);
  ol.innerHTML = "";
  if (!entries || !entries.length) {
    const li = document.createElement("li");
    li.className = "genome";
    li.innerHTML = "<em>(empty)</em>";
    ol.appendChild(li);
    return;
  }
  for (const g of entries) {
    const li = document.createElement("li");
    li.className = "genome";
    const score = g.score != null ? g.score.toFixed(2) : g.best_score?.toFixed?.(2) ?? "—";
    const status = g.status ? `<span class="${statusClass(g.status)}">${g.status}</span>` : "";
    const origin = g.origin ? `origin: ${g.origin}` : `era ${g.era_when_added}`;
    li.innerHTML = `
      <div class="meta">
        <span class="score">${score}</span>
        ${status}
        <span>${origin}</span>
        ${g.generation != null ? `<span>gen ${g.generation}</span>` : ""}
      </div>
      <div class="text">${escapeHtml(g.text || "")}</div>
    `;
    ol.appendChild(li);
  }
}

function escapeHtml(s) {
  return s.replace(/[&<>"']/g, (c) => ({
    "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;"
  })[c]);
}

function drawChart(history) {
  const svg = document.getElementById("chart");
  svg.innerHTML = "";
  if (!history || !history.length) return;
  const w = 400, h = 120, pad = 8;
  const max = Math.max(...history, 1);
  const min = Math.min(...history, 0);
  const range = Math.max(max - min, 0.01);
  const step = history.length > 1 ? (w - 2 * pad) / (history.length - 1) : 0;
  let d = "";
  history.forEach((v, i) => {
    const x = pad + i * step;
    const y = h - pad - ((v - min) / range) * (h - 2 * pad);
    d += (i === 0 ? "M" : "L") + x.toFixed(1) + " " + y.toFixed(1) + " ";
  });
  const path = document.createElementNS("http://www.w3.org/2000/svg", "path");
  path.setAttribute("d", d);
  path.setAttribute("fill", "none");
  path.setAttribute("stroke", "#58a6ff");
  path.setAttribute("stroke-width", "1.5");
  svg.appendChild(path);
}

async function refresh() {
  try {
    const s = await fetchState();
    badge("badge-era", `era #${s.era?.number ?? "?"}`);
    badge("badge-gen", `gen ${s.current_generation ?? "?"}`);
    badge("badge-stag", s.stagnation || "?");
    const best = s.score_history?.length ? Math.max(...s.score_history).toFixed(2) : "—";
    badge("badge-best", `best ${best} / ${(s.rubric_max_points ?? 0).toFixed(0)}`);

    const goalEl = document.getElementById("goal-statement");
    goalEl.textContent = s.goal?.statement || "no active goal";

    const rubric = document.getElementById("rubric");
    rubric.innerHTML = "";
    (s.goal?.rubric || []).forEach(c => {
      const span = document.createElement("span");
      span.textContent = `${c.name} (${c.max_points})`;
      rubric.appendChild(span);
    });

    drawChart(s.score_history || []);
    renderGenomeList("top-list", s.top || []);
    renderGenomeList("hall-list", s.hall_of_fame || []);

    const lessons = document.getElementById("lessons");
    lessons.innerHTML = "";
    (s.lessons || []).forEach(l => {
      const li = document.createElement("li");
      li.textContent = l;
      lessons.appendChild(li);
    });
    if (!s.lessons?.length) {
      const li = document.createElement("li");
      li.innerHTML = "<em>(no lessons yet — they appear after the first era reset)</em>";
      lessons.appendChild(li);
    }
  } catch (e) {
    console.error(e);
  }
}

function connectSSE() {
  const feed = document.getElementById("event-feed");
  const es = new EventSource("/api/events");
  es.onmessage = (m) => {
    let data; try { data = JSON.parse(m.data); } catch { return; }
    (data.events || []).forEach(ev => {
      const li = document.createElement("li");
      li.innerHTML = `<span class="kind">${ev.kind}</span> ${escapeHtml(JSON.stringify(ev.payload))}`;
      feed.prepend(li);
      while (feed.children.length > 50) feed.lastChild.remove();
    });
    if ((data.events || []).length) refresh();
  };
  es.onerror = () => {};
}

refresh();
setInterval(refresh, 5000);
connectSSE();
