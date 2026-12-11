// The page: collect mods, send them to the engine in a worker, and show the
// report.
import { drawGraph } from "./graph.js";

const $ = (id) => document.getElementById(id);
const SEVERITIES = ["low", "medium", "high", "critical"];

const state = {
  mods: [], // { id, name, kind: "archive" | "folder", file?, files?, size }
  nextId: 1,
  report: null,
  merged: [],
  minSeverity: "low",
  query: "",
  selected: null,
};

const worker = new Worker(new URL("./worker.js", import.meta.url), { type: "module" });
let pending = null;
worker.onmessage = (event) => {
  const message = event.data;
  if (message.type === "hello") {
    $("version").textContent = message.version;
    const select = $("game");
    for (const name of message.profiles) {
      const option = document.createElement("option");
      option.value = name;
      option.textContent = name === "bethesda" ? "Bethesda (Skyrim, Fallout, Starfield)" : "Any game";
      select.append(option);
    }
    return;
  }
  if (pending) {
    const { resolve, reject } = pending;
    pending = null;
    if (message.type === "result") resolve(message.result);
    else reject(new Error(message.message));
  }
};
worker.postMessage({ type: "hello" });

// ---------- Small helpers ----------

/** Make an element with text content. Mod names come from files, so the
 * page never puts them into HTML as markup. */
function h(tag, attrs = {}, ...children) {
  const node = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) {
    if (k === "class") node.className = v;
    else if (k.startsWith("on")) node.addEventListener(k.slice(2), v);
    else node.setAttribute(k, v);
  }
  for (const child of children.flat()) {
    if (child == null) continue;
    node.append(child instanceof Node ? child : document.createTextNode(String(child)));
  }
  return node;
}

function sevBadge(severity) {
  return h("span", { class: `sev ${severity}` }, severity.toUpperCase());
}

function humanSize(bytes) {
  const units = ["B", "KB", "MB", "GB"];
  let value = bytes;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) { value /= 1024; unit++; }
  return unit === 0 ? `${bytes} B` : `${value.toFixed(1)} ${units[unit]}`;
}

function setStatus(text, isError = false) {
  const status = $("status");
  status.textContent = text;
  status.classList.toggle("error", isError);
}

function download(name, text, type) {
  const url = URL.createObjectURL(new Blob([text], { type }));
  const link = h("a", { href: url, download: name });
  document.body.append(link);
  link.click();
  link.remove();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

// ---------- Collect mods ----------

function stem(name) {
  const dot = name.lastIndexOf(".");
  return dot > 0 ? name.slice(0, dot) : name;
}

function addArchive(file) {
  state.mods.push({ id: state.nextId++, name: stem(file.name), kind: "archive", file, size: file.size });
}

function addFolder(name, files) {
  if (files.length === 0) return;
  const size = files.reduce((sum, f) => sum + (f.file ? f.file.size : f.data.byteLength), 0);
  state.mods.push({ id: state.nextId++, name, kind: "folder", files, size });
}

/** Read every file under a dropped folder entry. */
async function readEntry(entry, prefix, out) {
  if (entry.isFile) {
    const file = await new Promise((resolve, reject) => entry.file(resolve, reject));
    out.push({ path: prefix + entry.name, file });
  } else if (entry.isDirectory) {
    const reader = entry.createReader();
    let batch;
    do {
      batch = await new Promise((resolve, reject) => reader.readEntries(resolve, reject));
      for (const child of batch) await readEntry(child, `${prefix}${entry.name}/`, out);
    } while (batch.length > 0);
  }
}

async function handleDrop(items) {
  const entries = [...items].map((item) => item.webkitGetAsEntry && item.webkitGetAsEntry()).filter(Boolean);
  for (const entry of entries) {
    if (entry.isDirectory) {
      const files = [];
      await readEntry(entry, "", files);
      // Remove the folder name, so paths are relative to the mod root.
      const cut = entry.name.length + 1;
      addFolder(entry.name, files.map((f) => ({ path: f.path.slice(cut), file: f.file })));
    } else {
      const file = await new Promise((resolve, reject) => entry.file(resolve, reject));
      addArchive(file);
    }
  }
  renderMods();
}

function handleFolderInput(fileList) {
  const files = [...fileList];
  if (files.length === 0) return;
  const root = files[0].webkitRelativePath.split("/")[0];
  addFolder(root, files.map((file) => ({ path: file.webkitRelativePath.slice(root.length + 1), file })));
  renderMods();
}

function loadDemo() {
  const enc = new TextEncoder();
  const bytes = (seed, n = 512) => {
    const out = new Uint8Array(n);
    let x = seed;
    for (let i = 0; i < n; i++) { x = (x * 1103515245 + 12345) >>> 0; out[i] = x >>> 24; }
    return out;
  };
  const folder = (name, files) => addFolder(name, files.map(([path, data]) => ({
    path, data: typeof data === "string" ? enc.encode(data) : data,
  })));
  state.mods = [];
  folder("Better Water", [
    ["textures/water/water01.dds", bytes(1, 4096)],
    ["meshes/water/plane.nif", bytes(2)],
    ["skse/plugins/betterwater.ini", "[Water]\nfReflection=0.8\nbFoam=1\n"],
    ["readme.txt", "Thanks for using Better Water!"],
  ]);
  folder("Water Patch", [
    ["textures/water/water01.dds", bytes(3, 4096)],
    ["skse/plugins/betterwater.ini", "[Water]\nfReflection=0.6\nbFoam=1\nfWaveHeight=1.2\n"],
    ["scripts/waterfx.pex", bytes(4)],
  ]);
  folder("HD Rocks", [
    ["textures/landscape/rock01.dds", bytes(5, 8192)],
    ["textures/water/water01.dds", bytes(3, 4096)],
    ["interface/config.json", '{"hud": {"scale": 1.0, "opacity": 0.9}}'],
  ]);
  folder("UI Tweaks", [
    ["interface/config.json", '{"hud": {"scale": 0.8, "opacity": 0.9}, "fonts": ["Futura"]}'],
    ["scripts/waterfx.pex", bytes(6)],
  ]);
  renderMods();
  setStatus("Loaded four demo mods. They are made up for this page.");
  analyze();
}

// ---------- Load order list ----------

function renderMods() {
  const list = $("mods");
  list.replaceChildren();
  state.mods.forEach((mod, index) => {
    const move = (delta) => {
      const target = index + delta;
      if (target < 0 || target >= state.mods.length) return;
      const [item] = state.mods.splice(index, 1);
      state.mods.splice(target, 0, item);
      renderMods();
    };
    const li = h("li", { draggable: "true", "data-index": index },
      h("span", { class: "mod-name", title: mod.name }, mod.name),
      h("span", { class: "mod-meta" }, `${mod.kind === "folder" ? `folder, ${mod.files.length} files` : "archive"}, ${humanSize(mod.size)}`),
      h("span", { class: "mod-buttons" },
        h("button", { class: "icon", type: "button", "aria-label": `Move ${mod.name} up`, onclick: () => move(-1) }, "↑"),
        h("button", { class: "icon", type: "button", "aria-label": `Move ${mod.name} down`, onclick: () => move(1) }, "↓"),
        h("button", { class: "icon", type: "button", "aria-label": `Remove ${mod.name}`, onclick: () => { state.mods.splice(index, 1); renderMods(); } }, "×"),
      ),
    );
    li.addEventListener("dragstart", (e) => { li.classList.add("dragging"); e.dataTransfer.setData("text/x-verdikt-index", String(index)); });
    li.addEventListener("dragend", () => li.classList.remove("dragging"));
    li.addEventListener("dragover", (e) => { if (e.dataTransfer.types.includes("text/x-verdikt-index")) { e.preventDefault(); li.classList.add("target"); } });
    li.addEventListener("dragleave", () => li.classList.remove("target"));
    li.addEventListener("drop", (e) => {
      const from = Number(e.dataTransfer.getData("text/x-verdikt-index"));
      if (Number.isNaN(from) || !e.dataTransfer.types.includes("text/x-verdikt-index")) return;
      e.preventDefault();
      e.stopPropagation();
      const [item] = state.mods.splice(from, 1);
      state.mods.splice(index, 0, item);
      renderMods();
    });
    list.append(li);
  });
  $("mods-empty").hidden = state.mods.length > 0;
  $("analyze").disabled = state.mods.length < 2;
}

// ---------- Analysis ----------

async function analyze() {
  if (state.mods.length < 2) return;
  $("analyze").disabled = true;
  const total = state.mods.reduce((sum, m) => sum + m.size, 0);
  setStatus(`Reading ${state.mods.length} mods (${humanSize(total)})...`);
  try {
    const mods = [];
    const transfer = [];
    for (const mod of state.mods) {
      if (mod.kind === "archive") {
        const data = await mod.file.arrayBuffer();
        mods.push({ kind: "archive", name: mod.file.name, data });
        transfer.push(data);
      } else {
        const files = [];
        for (const f of mod.files) {
          const data = f.file ? await f.file.arrayBuffer() : f.data.slice().buffer;
          files.push({ path: f.path, data });
          transfer.push(data);
        }
        mods.push({ kind: "folder", name: mod.name, files });
      }
    }
    const options = {
      game: $("game").value || "generic",
      deep: $("deep").checked,
      suggest_order: $("order").checked,
      merge_ini: true,
      registry: true,
    };
    const started = performance.now();
    const result = await new Promise((resolve, reject) => {
      pending = { resolve, reject };
      worker.postMessage({ type: "analyze", mods, options }, transfer);
    });
    const ms = Math.round(performance.now() - started);
    state.report = result.report;
    state.merged = result.merged;
    state.selected = null;
    setStatus(`Compared ${state.report.mods.length} mods in ${ms} ms.`);
    renderReport();
  } catch (error) {
    setStatus(error.message, true);
  } finally {
    $("analyze").disabled = state.mods.length < 2;
  }
}

// ---------- Report ----------

function renderReport() {
  const report = state.report;
  $("results").hidden = false;

  const highest = report.conflicts.reduce((max, c) => Math.max(max, SEVERITIES.indexOf(c.severity)), -1);
  const cards = [
    [report.mods.length, "mods"],
    [report.conflicts.length, report.conflicts.length === 1 ? "conflict" : "conflicts"],
    [report.pairs.length, report.pairs.length === 1 ? "pair of mods" : "pairs of mods"],
    [highest < 0 ? "none" : SEVERITIES[highest].toUpperCase(), "highest severity"],
    [report.redundant.length, "identical copies"],
  ];
  $("cards").replaceChildren(...cards.map(([value, label], i) => {
    const valueNode = h("div", { class: "value" }, value);
    if (i === 3 && highest >= 0) valueNode.style.color = `var(--${SEVERITIES[highest]})`;
    return h("div", { class: "card" }, valueNode, h("div", { class: "label" }, label));
  }));

  const registry = report.registry || [];
  $("registry").hidden = registry.length === 0;
  $("registry-list").replaceChildren(...registry.map((m) => h("div", { class: "item" },
    h("div", {}, sevBadge(m.severity), " ", h("strong", {}, m.title), " ", h("span", { class: "muted" }, `[${m.id}]`)),
    h("p", { class: "muted" }, `Mods: ${m.mods.join(", ")}`),
    h("p", {}, m.note),
    m.fix ? h("p", {}, h("strong", {}, "Fix: "), m.fix) : null,
    ...(m.links || []).map((link) => h("p", {}, h("a", { href: link, rel: "noopener noreferrer", target: "_blank" }, link))),
  )));

  const order = report.suggested_order;
  $("suggested").hidden = !order;
  $("suggested-list").replaceChildren(...(order || []).map((name) => h("li", {}, name)));

  $("merged").hidden = state.merged.length === 0;
  $("merged-list").replaceChildren(...state.merged.map((m) => {
    const note = (report.patches || []).find((p) => p.path === m.path);
    const count = note ? note.overlaps.length : 0;
    const overlaps = count === 0 ? "" : ` (${count} ${count === 1 ? "key overlaps" : "keys overlap"})`;
    const name = m.path.split("/").pop();
    return h("li", {},
      h("a", { href: "#", onclick: (e) => { e.preventDefault(); download(name, m.text, "text/plain"); } }, m.path),
      h("span", { class: "muted" }, overlaps));
  }));

  const warnings = report.warnings || [];
  $("warnings").hidden = warnings.length === 0;
  $("warnings-list").replaceChildren(...warnings.map((w) => h("li", {}, w)));

  drawGraph($("graph"), report);
  renderChips();
  renderRows();
  $("detail").hidden = true;
}

function renderChips() {
  $("chips").replaceChildren(...SEVERITIES.map((s) => h("button", {
    type: "button",
    "aria-pressed": String(state.minSeverity === s),
    onclick: () => { state.minSeverity = s; renderChips(); renderRows(); },
  }, s === "low" ? "All" : `${s}+`)));
}

function visibleConflicts() {
  const min = SEVERITIES.indexOf(state.minSeverity);
  const query = state.query.toLowerCase();
  return state.report.conflicts
    .filter((c) => SEVERITIES.indexOf(c.severity) >= min)
    .filter((c) => !query || c.path.includes(query) || c.providers.some((p) => p.mod.toLowerCase().includes(query)))
    .sort((a, b) => SEVERITIES.indexOf(b.severity) - SEVERITIES.indexOf(a.severity) || a.path.localeCompare(b.path));
}

function renderRows() {
  const rows = visibleConflicts();
  $("rows").replaceChildren(...rows.map((c) => {
    const tr = h("tr", { tabindex: "0", class: state.selected === c ? "selected" : "" },
      h("td", {}, sevBadge(c.severity)),
      h("td", { class: "path" }, c.path),
      h("td", { class: "chain" }, c.providers.map((p) => p.mod).join(" → ")),
      h("td", { class: "winner" }, c.winner));
    const open = () => { state.selected = c; renderRows(); renderDetail(c); };
    tr.addEventListener("click", open);
    tr.addEventListener("keydown", (e) => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); open(); } });
    return tr;
  }));
  $("rows-empty").hidden = rows.length > 0;
}

function renderDetail(c) {
  const detail = $("detail");
  detail.hidden = false;
  const providers = h("ol", { class: "providers" }, ...c.providers.map((p) => h("li", {},
    h("strong", {}, p.mod), " ",
    h("span", { class: "hash" }, `${p.hash.slice(0, 12)}  ${humanSize(p.size)}`),
    p.container ? h("span", { class: "muted" }, `  in ${p.container}`) : null,
    p.mod === c.winner ? h("span", { class: "wins" }, "wins") : null,
  )));
  detail.replaceChildren(
    h("div", { class: "panel-head" }, h("h2", {}, "Details"), sevBadge(c.severity)),
    h("h3", {}, c.path),
    h("p", { class: "muted" }, "Load order. The last copy that the game reads wins:"),
    providers,
    renderDiff(c),
  );
  detail.scrollIntoView({ behavior: "smooth", block: "nearest" });
}

function renderDiff(c) {
  const diff = c.diff;
  if (!diff) {
    const isText = /\.(ini|cfg|json|xml|toml|ya?ml|txt|lua|py|psc|csv)$/.test(c.path);
    return h("p", { class: "muted" }, isText
      ? "Turn on \"Show text differences\" and analyze again to see the difference."
      : "This is not a text file, so there is no difference to show.");
  }
  if (diff.kind === "skipped") return h("p", { class: "muted" }, `No difference: ${diff.reason}.`);
  if (diff.kind === "keys") {
    if (diff.changes.length === 0) return h("p", { class: "muted" }, "The keys and values are the same. Only the layout of the file differs.");
    const mods = diff.changes[0].values.map((v) => v.mod);
    return h("table", { class: "keys" },
      h("thead", {}, h("tr", {}, h("th", {}, "Key"), ...mods.map((m) => h("th", {}, m)))),
      h("tbody", {}, ...diff.changes.map((change) => h("tr", {},
        h("td", {}, change.key),
        ...change.values.map((v) => v.value == null ? h("td", { class: "none" }, "not set") : h("td", {}, v.value))))));
  }
  const pre = h("pre", { class: "diff" });
  for (const d of diff.diffs) {
    for (const line of d.text.split("\n")) {
      let cls = "";
      if (line.startsWith("+++") || line.startsWith("---")) cls = "head";
      else if (line.startsWith("+")) cls = "add";
      else if (line.startsWith("-")) cls = "del";
      else if (line.startsWith("@@")) cls = "hunk";
      pre.append(h("span", { class: cls }, line), "\n");
    }
    if (d.truncated) pre.append(h("span", { class: "hunk" }, "... the diff is cut here"), "\n");
  }
  return pre;
}

// ---------- Wiring ----------

const drop = $("drop");
drop.addEventListener("click", (e) => { if (e.target === drop || e.target.closest(".drop-inner") && !e.target.closest("button")) $("file-input").click(); });
drop.addEventListener("keydown", (e) => { if (e.target === drop && (e.key === "Enter" || e.key === " ")) { e.preventDefault(); $("file-input").click(); } });
drop.addEventListener("dragover", (e) => { if (e.dataTransfer.types.includes("Files")) { e.preventDefault(); drop.classList.add("over"); } });
drop.addEventListener("dragleave", () => drop.classList.remove("over"));
drop.addEventListener("drop", (e) => {
  e.preventDefault();
  drop.classList.remove("over");
  handleDrop(e.dataTransfer.items).catch((error) => setStatus(error.message, true));
});
$("pick-files").addEventListener("click", (e) => { e.stopPropagation(); $("file-input").click(); });
$("pick-folder").addEventListener("click", (e) => { e.stopPropagation(); $("folder-input").click(); });
$("demo").addEventListener("click", (e) => { e.stopPropagation(); loadDemo(); });
$("file-input").addEventListener("change", (e) => { [...e.target.files].forEach(addArchive); e.target.value = ""; renderMods(); });
$("folder-input").addEventListener("change", (e) => { handleFolderInput(e.target.files); e.target.value = ""; });
$("analyze").addEventListener("click", analyze);
$("clear").addEventListener("click", () => { state.mods = []; renderMods(); $("results").hidden = true; setStatus(""); });
$("search").addEventListener("input", (e) => { state.query = e.target.value; renderRows(); });
$("download-json").addEventListener("click", () => download("verdikt-report.json", JSON.stringify(state.report, null, 2), "application/json"));
window.addEventListener("resize", () => { if (state.report) drawGraph($("graph"), state.report); });

renderMods();
