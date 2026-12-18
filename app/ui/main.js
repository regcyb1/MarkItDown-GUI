// DocDrop UI. Plain JS on Tauri's global API (app.withGlobalTauri).
const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const { open } = window.__TAURI__.dialog;
const { getCurrentWebview } = window.__TAURI__.webview;

const $ = (id) => document.getElementById(id);
const previewGuard = makeLatestGuard();
const CONCURRENCY = 2;

// ---- settings (persisted in the webview's localStorage) ----
const settings = Object.assign(
  { out: "same", outputDir: null, backend: "auto", ocr: true, watchOn: false, watchDir: null },
  JSON.parse(localStorage.getItem("docdrop.settings") || "{}"),
);
const saveSettings = () => localStorage.setItem("docdrop.settings", JSON.stringify(settings));

// ---- queue state ----
let items = []; // {id, path, status: waiting|converting|done|failed, result, error, autoSave}
let selectedId = null;
let nextId = 1;
let mode = "rendered";

const baseName = (p) => p.split(/[\\/]/).pop();
const outputDir = () => (settings.out === "custom" ? settings.outputDir : null);

function toast(msg) {
  const t = $("toast");
  t.textContent = msg;
  t.classList.add("show");
  clearTimeout(toast.timer);
  toast.timer = setTimeout(() => t.classList.remove("show"), 2200);
}

// ---- adding files ----
async function addPaths(paths, { autoSave = false } = {}) {
  const files = await invoke("expand_paths", { paths });
  if (!files.length) {
    toast("No supported files found.");
    return;
  }
  for (const path of files) {
    items.push({ id: nextId++, path, status: "waiting", autoSave });
  }
  renderQueue();
  runQueue();
}

// ---- conversion ----
let running = 0;
function runQueue() {
  while (running < CONCURRENCY) {
    const item = items.find((i) => i.status === "waiting");
    if (!item) return;
    running++;
    convertItem(item).finally(() => {
      running--;
      runQueue();
    });
  }
}

async function convertItem(item) {
  item.status = "converting";
  item.error = null;
  renderQueue();
  try {
    item.result = await invoke("convert", {
      path: item.path,
      backendName: settings.backend,
      ocr: settings.ocr,
      ocrLang: settings.ocrLang || null,
    });
    if (!item.result.markdown.trim()) {
      // Never save an empty .md: show why instead.
      throw item.result.warnings.join(" ") || "No text found in this file.";
    }
    item.status = "done";
    if (item.autoSave) await saveItem(item, { quiet: true });
    if (selectedId === null) selectedId = item.id;
  } catch (e) {
    item.status = "failed";
    item.error = String(e);
  }
  renderQueue();
  if (item.id === selectedId) renderPreview();
}

async function saveItem(item, { quiet = false } = {}) {
  if (item.status !== "done") return false;
  try {
    const dest = await invoke("save_markdown", {
      source: item.path,
      markdown: item.result.markdown,
      outputDir: outputDir(),
    });
    item.savedTo = dest;
    if (!quiet) toast(`Saved ${baseName(dest)}`);
    renderQueue();
    return true;
  } catch (e) {
    toast(String(e));
    return false;
  }
}

// ---- rendering ----
const STATUS_TEXT = { waiting: "Waiting", converting: "Converting…", done: "Done", failed: "Failed" };

function renderQueue() {
  const ul = $("queue");
  ul.replaceChildren(
    ...items.map((item) => {
      const li = document.createElement("li");
      li.setAttribute("role", "option");
      li.setAttribute("aria-selected", String(item.id === selectedId));
      li.tabIndex = 0;
      const name = document.createElement("span");
      name.className = "name";
      name.textContent = baseName(item.path);
      name.title = item.path;
      const status = document.createElement("span");
      status.className = `status ${item.status}`;
      status.textContent = STATUS_TEXT[item.status];
      const detail = document.createElement("span");
      detail.className = "detail";
      if (item.status === "done") {
        const r = item.result;
        const warn = r.warnings.length ? ` · ${r.warnings.length} warning(s)` : "";
        const saved = item.savedTo ? ` · saved` : "";
        detail.textContent = `${r.format} via ${r.backend_used}${warn}${saved}`;
      } else if (item.status === "failed") {
        detail.classList.add("error");
        detail.textContent = item.error;
      }
      li.append(name, status, detail);
      const select = () => {
        selectedId = item.id;
        renderQueue();
        renderPreview();
      };
      li.addEventListener("click", select);
      li.addEventListener("keydown", (e) => {
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          select();
        }
      });
      return li;
    }),
  );
  $("convert-all").disabled = !items.some((i) => i.status === "failed" || i.status === "waiting");
  $("save-all").disabled = !items.some((i) => i.status === "done");
  $("clear").disabled = items.length === 0;
}

const selected = () => items.find((i) => i.id === selectedId);

async function renderPreview() {
  const token = previewGuard.next();
  const item = selected();
  const md = item?.status === "done" ? item.result.markdown : "";
  $("copy").disabled = $("save").disabled = !md;
  $("raw").value = md;
  if (!item) {
    $("meta").textContent = "";
    $("rendered").innerHTML = '<p class="hint">Select a converted file to preview it.</p>';
    return;
  }
  const r = item.result;
  $("meta").textContent =
    item.status === "done"
      ? `${item.path} · ${r.format} via ${r.backend_used}` +
        (r.warnings.length ? ` · Warnings: ${r.warnings.join("; ")}` : "")
      : `${item.path} · ${STATUS_TEXT[item.status]}`;
  // render_markdown escapes any raw HTML from the document, so innerHTML is safe here.
  const html = md ? await invoke("render_markdown", { markdown: md }) : "";
  // Selection may have changed while rendering: only the latest call may paint.
  if (previewGuard.isCurrent(token)) $("rendered").innerHTML = html;
}

function setMode(m) {
  mode = m;
  $("tab-rendered").setAttribute("aria-selected", String(m === "rendered"));
  $("tab-raw").setAttribute("aria-selected", String(m === "raw"));
  $("rendered").hidden = m !== "rendered";
  $("raw").hidden = m !== "raw";
}

async function copyCurrent() {
  const item = selected();
  if (item?.status !== "done") return;
  await navigator.clipboard.writeText(item.result.markdown);
  toast("Markdown copied");
}

// ---- settings UI ----
function renderSettings() {
  document.querySelector(`input[name="out"][value="${settings.out}"]`).checked = true;
  $("output-path").textContent = settings.outputDir || "(none)";
  $("backend").value = settings.backend;
  $("ocr-on").checked = settings.ocr;
  $("ocr-lang").value = settings.ocrLang || "";
  $("watch-on").checked = settings.watchOn;
  $("watch-path").textContent = settings.watchDir || "(none)";
}

async function applyWatch() {
  try {
    if (settings.watchOn && settings.watchDir) {
      await invoke("start_watch", { dir: settings.watchDir });
      toast(`Watching ${baseName(settings.watchDir)}`);
    } else {
      await invoke("stop_watch");
    }
  } catch (e) {
    settings.watchOn = false;
    saveSettings();
    renderSettings();
    toast(String(e));
  }
}

// ---- wiring ----
function wire() {
  $("add-files").onclick = async () => {
    const picked = await open({ multiple: true, directory: false });
    if (picked) addPaths([].concat(picked));
  };
  $("add-folder").onclick = async () => {
    const picked = await open({ multiple: false, directory: true });
    if (picked) addPaths([picked]);
  };
  $("convert-all").onclick = () => {
    items.filter((i) => i.status === "failed").forEach((i) => (i.status = "waiting"));
    renderQueue();
    runQueue();
  };
  $("save-all").onclick = async () => {
    const done = items.filter((i) => i.status === "done");
    let ok = 0;
    for (const i of done) if (await saveItem(i, { quiet: true })) ok++;
    toast(`Saved ${ok} of ${done.length} file(s)`);
  };
  $("clear").onclick = () => {
    items = items.filter((i) => i.status === "converting");
    selectedId = null;
    renderQueue();
    renderPreview();
  };
  $("copy").onclick = copyCurrent;
  $("save").onclick = () => selected() && saveItem(selected());
  $("tab-rendered").onclick = () => setMode("rendered");
  $("tab-raw").onclick = () => setMode("raw");
  // Never navigate the app window away from DocDrop when a preview link is clicked.
  $("rendered").addEventListener("click", (e) => {
    if (e.target.closest("a")) e.preventDefault();
  });

  $("settings-toggle").onclick = () => {
    const s = $("settings");
    s.hidden = !s.hidden;
    $("settings-toggle").setAttribute("aria-expanded", String(!s.hidden));
  };
  document.querySelectorAll('input[name="out"]').forEach((r) =>
    r.addEventListener("change", () => {
      settings.out = r.value;
      saveSettings();
    }),
  );
  $("pick-output").onclick = async () => {
    const dir = await open({ directory: true });
    if (dir) {
      Object.assign(settings, { outputDir: dir, out: "custom" });
      saveSettings();
      renderSettings();
    }
  };
  $("backend").onchange = (e) => {
    settings.backend = e.target.value;
    saveSettings();
  };
  $("ocr-on").onchange = (e) => {
    settings.ocr = e.target.checked;
    saveSettings();
  };
  $("ocr-lang").onchange = (e) => {
    settings.ocrLang = e.target.value.trim();
    saveSettings();
  };
  $("watch-on").onchange = async (e) => {
    settings.watchOn = e.target.checked;
    if (settings.watchOn && !settings.watchDir) {
      settings.watchDir = await open({ directory: true });
      if (!settings.watchDir) settings.watchOn = false;
    }
    saveSettings();
    renderSettings();
    applyWatch();
  };
  $("pick-watch").onclick = async () => {
    const dir = await open({ directory: true });
    if (dir) {
      settings.watchDir = dir;
      saveSettings();
      renderSettings();
      applyWatch();
    }
  };

  getCurrentWebview().onDragDropEvent((e) => {
    const t = e.payload.type;
    $("drop").classList.toggle("over", t === "enter" || t === "over");
    if (t === "drop") addPaths(e.payload.paths);
  });
  listen("watch-file", (e) => addPaths([e.payload], { autoSave: true }));
  // Menu-bar / tray menu: "Convert Files…" and "Convert Folder…".
  listen("tray-pick", (e) => (e.payload === "folder" ? $("add-folder") : $("add-files")).click());

  document.addEventListener("keydown", (e) => {
    const mod = e.ctrlKey || e.metaKey;
    // Ctrl+C copies the Markdown unless the user has selected text to copy.
    if (mod && e.key === "c" && !String(window.getSelection())) {
      e.preventDefault();
      copyCurrent();
    }
  });
}

async function init() {
  wire();
  renderSettings();
  renderQueue();
  renderPreview();
  setMode(mode);
  if (settings.watchOn) applyWatch();
  $("python-banner").hidden = await invoke("python_available");
}

init();
