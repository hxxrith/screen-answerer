// Thin shim. All question extraction, AI prompting and answer formatting live
// in the Rust/WASM core (wasm/screen_answerer_wasm.js).

const BTN_ID = "sa-rust-floating-btn";
const ANALYSIS_ID = "sa-rust-analysis";

let wasm = null;
let running = false;

async function loadWasm() {
  if (wasm) return wasm;
  const url = chrome.runtime.getURL("wasm/screen_answerer_wasm.js");
  wasm = await import(url);
  await wasm.default();
  return wasm;
}

function visibleText(el) {
  if (!el.getClientRects || el.getClientRects().length === 0) return "";
  const r = el.getBoundingClientRect();
  if (r.width < 8 || r.height < 6) return "";
  const s = getComputedStyle(el);
  if (s.display === "none" || s.visibility === "hidden" || s.opacity === "0") return "";
  return (el.innerText || el.textContent || "").replace(/\s+/g, " ").trim();
}

function deepNodes() {
  const out = [];
  const walk = (root) => {
    const all = root.querySelectorAll ? root.querySelectorAll("*") : [];
    for (const el of all) {
      const t = visibleText(el);
      if (t) out.push({ selector: el.tagName.toLowerCase() + (el.className && typeof el.className === "string" ? "." + el.className.trim().split(/\s+/).join(".") : ""), text: t, visible: true });
      if (el.shadowRoot) walk(el.shadowRoot);
    }
  };
  walk(document);
  return out.slice(0, 400);
}

function snapshot() {
  return {
    url: location.href,
    title: document.title,
    text: (document.body?.innerText || "").slice(0, 20000),
    nodes: deepNodes(),
  };
}

function detectPlatform(hostname) {
  if (/netacad\.com$/.test(hostname)) return "netacad";
  if (/(wayground|quizizz)\.com$/.test(hostname)) return "wayground";
  if (/docs\.google\.com$/.test(hostname)) return "googleform";
  return "custom";
}

async function settings() {
  const s = await chrome.storage.sync.get([
    "baseUrl", "apiKey", "model", "temperature", "maxTokens",
    "platformMode", "platformOverride", "placement", "edgeSide", "edgeWidth",
  ]);
  return {
    base_url: s.baseUrl || "http://127.0.0.1:20128/v1",
    api_key: s.apiKey || "",
    model: s.model || "local-model",
    temperature: typeof s.temperature === "number" ? s.temperature : 0.1,
    max_tokens: s.maxTokens || 1024,
    platformMode: s.platformMode || "auto",
    platformOverride: s.platformOverride || "custom",
    placement: s.placement || "platform-default",
    edgeSide: s.edgeSide || "right",
    edgeWidth: s.edgeWidth || 360,
  };
}

function renderCards(plan) {
  document.getElementById(ANALYSIS_ID)?.remove();
  const edge = plan.placement === "edge";
  const box = document.createElement(edge ? "aside" : "div");
  box.id = ANALYSIS_ID;
  box.setAttribute("data-placement", plan.placement);
  Object.assign(box.style, edge ? {
    position: "fixed", top: "12px", right: plan.edge_side === "left" ? "auto" : "12px",
    left: plan.edge_side === "left" ? "12px" : "auto", width: plan.edge_width + "px",
    maxHeight: "calc(100vh - 24px)", overflow: "auto", zIndex: "2147483646",
    background: "#161d29", color: "#e8edf5", border: "1px solid #35435a",
    borderRadius: "10px", font: "13px system-ui", padding: "4px 0",
  } : {
    position: "fixed", bottom: "12px", left: "12px", width: "420px",
    maxHeight: "45vh", overflow: "auto", zIndex: "2147483646",
    background: "#161d29", color: "#e8edf5", border: "1px solid #35435a",
    borderRadius: "10px", font: "13px system-ui", padding: "4px 0",
  });
  const head = document.createElement("div");
  head.textContent = `AI answers · ${plan.platform} · ${plan.placement}` +
    ` · ${plan.cards.length} question${plan.cards.length === 1 ? "" : "s"}`;
  Object.assign(head.style, { padding: "9px 12px", background: "#1d2635", borderBottom: "1px solid #35435a", fontWeight: "600" });
  box.appendChild(head);
  for (const c of plan.cards) {
    const card = document.createElement("div");
    Object.assign(card.style, { margin: "10px 12px", padding: "9px 10px", background: "#222c3c", border: "1px solid #35435a", borderRadius: "7px" });
    const q = document.createElement("div");
    q.textContent = `${c.index}. ${c.question.slice(0, 160)}`;
    q.style.cssText = "color:#9fb3cf;font-size:12px;margin-bottom:6px";
    const a = document.createElement("div");
    a.textContent = c.answer;
    a.style.cssText = "color:#7ee2a8;font-weight:600;white-space:pre-wrap";
    card.appendChild(q); card.appendChild(a); box.appendChild(card);
  }
  (document.body || document.documentElement).appendChild(box);
}

async function processPage() {
  if (running) return;
  running = true;
  try {
    const mod = await loadWasm();
    const cfg = await settings();
    const platform = cfg.platformMode === "auto"
      ? detectPlatform(location.hostname)
      : cfg.platformOverride;
    const placement = cfg.placement === "platform-default"
      ? (platform === "custom" ? "edge" : "inline")
      : cfg.placement;
    const snap = snapshot();
    const questions = await mod.extract(snap);
    if (!questions || questions.length === 0) return;
    const label = platform === "googleform" ? "Google Forms" : platform === "netacad" ? "NetAcad" : platform === "wayground" ? "Wayground" : "Custom";
    const ai = {
      base_url: cfg.base_url, api_key: cfg.api_key, model: cfg.model,
      temperature: cfg.temperature, max_tokens: cfg.max_tokens,
      timeout_secs: 30, concurrency: 8,
    };
    const answers = await mod.ask(questions, ai, label);
    const plan = await mod.plan(platform, placement, cfg.edgeSide, cfg.edgeWidth, questions, answers);
    renderCards(plan);
  } catch (e) {
    console.error("screen-answerer: process failed", e);
  } finally {
    running = false;
  }
}

function injectButton() {
  if (window.top !== window || document.getElementById(BTN_ID)) return;
  const btn = document.createElement("button");
  btn.id = BTN_ID;
  btn.textContent = "AI";
  btn.title = "Answer everything on this screen";
  Object.assign(btn.style, {
    position: "fixed", left: "10px", top: "50%", zIndex: "2147483647",
    width: "38px", height: "38px", borderRadius: "50%", border: "none",
    background: "#007bff", color: "#fff", fontWeight: "700", cursor: "pointer",
  });
  btn.addEventListener("click", processPage);
  (document.body || document.documentElement).appendChild(btn);
}

injectButton();
chrome.runtime.onMessage.addListener((req, _sender, reply) => {
  if (req.action === "processPage") {
    processPage().then(() => reply({ ok: true }));
    return true;
  }
  return false;
});
