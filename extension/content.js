// Injected only after the user invokes the extension for this tab.
(() => {
if (globalThis.__screenAnswererListener) return;
globalThis.__screenAnswererListener = true;
const ANALYSIS_ID = "sa-rust-analysis";

let wasm = null;
let pending;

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
      if (out.length >= 400) break;
      if (t) out.push({ selector: el.tagName.toLowerCase() + (el.className && typeof el.className === "string" ? "." + el.className.trim().split(/\s+/).join(".") : ""), text: t.slice(0, 4000), visible: true });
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


async function handle(req) {
  if (req.action === "extractQuestions") {
    if (location.href !== req.url) throw new Error("The document changed before extraction.");
    const mod = await loadWasm();
    const questions = await mod.extract(snapshot());
    const runId = Array.from(crypto.getRandomValues(new Uint32Array(4))).join('-');
    pending = { runId, questions };
    return { runId, questions };
  }
  if (req.action === "renderAnswers" && pending?.runId === req.runId) {
    const { questions } = pending;
    pending = null;
    const mod = await loadWasm();
    const plan = mod.plan(req.platform, req.placement, req.edgeSide, req.edgeWidth, questions, req.answers);
    renderCards(plan);
    return { ok: true };
  }
  return { error: "No matching page run." };
}
chrome.runtime.onMessage.addListener((req, sender, reply) => {
  if (sender.id !== chrome.runtime.id || sender.tab ||
      !["extractQuestions", "renderAnswers"].includes(req?.action)) return false;
  handle(req).then(reply, () => reply({ error: "Unable to extract or render questions; check the WASM build." }));
  return true;
});
})();
