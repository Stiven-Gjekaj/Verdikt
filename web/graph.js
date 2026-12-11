// A small force layout for the conflict graph. Each mod is a node. Each
// pair of mods with conflicts is an edge.

const SVG = "http://www.w3.org/2000/svg";
const COLORS = { critical: "#ef5350", high: "#f5b041", medium: "#4fc3f7", low: "#66bb6a" };

function el(name, attrs = {}) {
  const node = document.createElementNS(SVG, name);
  for (const [k, v] of Object.entries(attrs)) node.setAttribute(k, v);
  return node;
}

/** Place the nodes with a simple spring model. The result does not change
 * between runs, because the start positions come from the node order. */
function layout(names, pairs, width, height) {
  const n = names.length;
  const cx = width / 2;
  const cy = height / 2;
  const radius = Math.min(width, height) * 0.36;
  const pos = names.map((_, i) => ({
    x: cx + radius * Math.cos((2 * Math.PI * i) / n - Math.PI / 2),
    y: cy + radius * Math.sin((2 * Math.PI * i) / n - Math.PI / 2),
  }));
  if (n < 3) return n === 2 ? fit(pos, width, height) : pos;
  const index = new Map(names.map((name, i) => [name, i]));
  const edges = pairs.map((p) => [index.get(p.mod_a), index.get(p.mod_b)]);
  const ideal = Math.sqrt((width * height) / n) * 0.55;
  for (let step = 0; step < 300; step++) {
    const force = pos.map(() => ({ x: 0, y: 0 }));
    for (let i = 0; i < n; i++) {
      for (let j = i + 1; j < n; j++) {
        const dx = pos[i].x - pos[j].x;
        const dy = pos[i].y - pos[j].y;
        const d = Math.max(Math.hypot(dx, dy), 1);
        const push = (ideal * ideal) / d;
        force[i].x += (dx / d) * push; force[i].y += (dy / d) * push;
        force[j].x -= (dx / d) * push; force[j].y -= (dy / d) * push;
      }
    }
    for (const [a, b] of edges) {
      const dx = pos[a].x - pos[b].x;
      const dy = pos[a].y - pos[b].y;
      const d = Math.max(Math.hypot(dx, dy), 1);
      const pull = (d * d) / ideal;
      force[a].x -= (dx / d) * pull; force[a].y -= (dy / d) * pull;
      force[b].x += (dx / d) * pull; force[b].y += (dy / d) * pull;
    }
    const heat = 12 * (1 - step / 300) + 0.5;
    for (let i = 0; i < n; i++) {
      // A weak pull to the center keeps parts that are not connected close.
      force[i].x += (cx - pos[i].x) * 0.02 * ideal / 10;
      force[i].y += (cy - pos[i].y) * 0.02 * ideal / 10;
      const f = Math.max(Math.hypot(force[i].x, force[i].y), 1e-6);
      pos[i].x += (force[i].x / f) * Math.min(f, heat);
      pos[i].y += (force[i].y / f) * Math.min(f, heat);
    }
  }
  return fit(pos, width, height);
}

/** Scale the positions so that the graph fills the area, with room for the
 * labels at the edges. */
function fit(pos, width, height) {
  const padX = 90;
  const padY = 30;
  const xs = pos.map((p) => p.x);
  const ys = pos.map((p) => p.y);
  const [minX, maxX, minY, maxY] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
  const spanX = Math.max(maxX - minX, 1);
  const spanY = Math.max(maxY - minY, 1);
  return pos.map((p) => ({
    x: maxX === minX ? width / 2 : padX + ((p.x - minX) / spanX) * (width - 2 * padX),
    y: maxY === minY ? height / 2 : padY + ((p.y - minY) / spanY) * (height - 2 * padY),
  }));
}

/** Draw the graph into an SVG element. */
export function drawGraph(svg, report) {
  svg.replaceChildren();
  const width = svg.clientWidth || 640;
  const height = svg.clientHeight || 360;
  svg.setAttribute("viewBox", `0 0 ${width} ${height}`);
  const names = report.mods.map((m) => m.name);
  const pos = layout(names, report.pairs, width, height);
  const index = new Map(names.map((name, i) => [name, i]));

  const edgeLayer = el("g");
  const nodeLayer = el("g");
  svg.append(edgeLayer, nodeLayer);

  const edges = report.pairs.map((p) => {
    const a = pos[index.get(p.mod_a)];
    const b = pos[index.get(p.mod_b)];
    const line = el("line", {
      x1: a.x, y1: a.y, x2: b.x, y2: b.y,
      stroke: COLORS[p.max_severity],
      "stroke-width": 1.5 + Math.log2(p.count + 1) * 1.5,
      class: "edge",
    });
    const title = el("title");
    title.textContent = `${p.mod_a} and ${p.mod_b}: ${p.count} ${p.count === 1 ? "file" : "files"}, highest ${p.max_severity}`;
    line.append(title);
    edgeLayer.append(line);
    return { line, pair: p };
  });

  names.forEach((name, i) => {
    const group = el("g", { class: "node", transform: `translate(${pos[i].x},${pos[i].y})` });
    const label = name.length > 22 ? name.slice(0, 21) + "…" : name;
    const text = el("text", { "text-anchor": "middle", "dominant-baseline": "central" });
    text.textContent = label;
    const w = Math.max(60, label.length * 7.2 + 20);
    const rect = el("rect", { x: -w / 2, y: -14, width: w, height: 28, rx: 8 });
    const title = el("title");
    title.textContent = name;
    group.append(rect, text, title);
    group.addEventListener("mouseenter", () => {
      group.classList.add("active");
      for (const e of edges) {
        const touches = e.pair.mod_a === name || e.pair.mod_b === name;
        e.line.classList.toggle("dim", !touches);
      }
    });
    group.addEventListener("mouseleave", () => {
      group.classList.remove("active");
      for (const e of edges) e.line.classList.remove("dim");
    });
    nodeLayer.append(group);
  });

  if (report.pairs.length === 0) {
    const text = el("text", { x: width / 2, y: height - 16, "text-anchor": "middle" });
    text.textContent = "No pair of mods has a conflict.";
    svg.append(text);
  }
}
