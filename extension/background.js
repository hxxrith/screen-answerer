import { DEFAULT_URL, parseProvider, safeUi } from "./provider-config.js";

const CONFIG = "localProvider";
const LEGACY_KEYS = ["apiKey", "baseUrl", "model", "temperature", "maxTokens"];
const UI_KEYS = ["platformMode", "platformOverride", "placement", "edgeSide", "edgeWidth"];
const IN_PROGRESS = new Set();
let bootstrap;
function ready() {
  return bootstrap ??= (async () => {
    await chrome.storage.local.setAccessLevel({ accessLevel: "TRUSTED_CONTEXTS" });
    const local = await chrome.storage.local.get(CONFIG);
    const legacy = await chrome.storage.sync.get(LEGACY_KEYS);
    if (!local[CONFIG] && Object.keys(legacy).length) {
      let base = DEFAULT_URL;
      let key = "";
      try {
        base = parseProvider(legacy.baseUrl || DEFAULT_URL).base;
        key = typeof legacy.apiKey === "string" ? legacy.apiKey.trim() : "";
      } catch { /* Never pair a legacy key with a different endpoint. */ }
      await chrome.storage.local.set({
        [CONFIG]: { baseUrl: base, apiKey: key, model: legacy.model || "local-model",
          temperature: legacy.temperature, maxTokens: legacy.maxTokens },
      });
    }
    await chrome.storage.sync.remove(LEGACY_KEYS);
  })().catch((error) => { bootstrap = undefined; throw error; });
}
async function readSettings() {
  await ready();
  const data = (await chrome.storage.local.get(CONFIG))[CONFIG] || {};
  return {
    endpoint: parseProvider(data.baseUrl || DEFAULT_URL),
    apiKey: typeof data.apiKey === "string" && /^[!-~]{1,1024}$/.test(data.apiKey) ? data.apiKey : "",
    model: typeof data.model === "string" && /^[\x20-\x7E]{1,128}$/.test(data.model) ? data.model : "local-model",
    temperature: Number.isFinite(data.temperature) && data.temperature >= 0 && data.temperature <= 2 ? data.temperature : 0.1,
    maxTokens: Number.isInteger(data.maxTokens) && data.maxTokens >= 1 && data.maxTokens <= 8192 ? data.maxTokens : 1024,
    ...safeUi(await chrome.storage.sync.get(UI_KEYS)),
  };
}
function popupSender(sender) {
  return sender.id === chrome.runtime.id && !sender.tab &&
    sender.url === chrome.runtime.getURL("popup.html");
}
async function saveSettings(request) {
  const previous = await readSettings();
  const endpoint = parseProvider(request.baseUrl);
  if (typeof request.apiKey !== "string" || (request.apiKey && !/^[!-~]{1,1024}$/.test(request.apiKey)) ||
      typeof request.model !== "string" || !/^[\x20-\x7E]{1,128}$/.test(request.model)) {
    throw new Error("Invalid API key or model.");
  }
  const apiKey = request.apiKey || (endpoint.base === previous.endpoint.base ? previous.apiKey : "");
  await chrome.storage.local.set({ [CONFIG]: {
    baseUrl: endpoint.base, apiKey, model: request.model,
    temperature: previous.temperature, maxTokens: previous.maxTokens,
  } });
  await chrome.storage.sync.set(safeUi(request));
  if (previous.endpoint.permission !== endpoint.permission) {
    await chrome.permissions.remove({ origins: [previous.endpoint.permission] });
  }
  return { ok: true, baseUrl: endpoint.base };
}
async function activeTab() {
  const [tab] = await chrome.tabs.query({ active: true, currentWindow: true });
  if (!Number.isInteger(tab?.id) || !/^https?:\/\//.test(tab.url || "")) {
    throw new Error("Open a supported web tab and invoke the extension there.");
  }
  return tab;
}
function sanitizeQuestions(questions) {
  if (!Array.isArray(questions) || questions.length > 100) throw new Error("Invalid question list.");
  const mapped = questions.map((q) => {
    if (typeof q?.id !== "string" || q.id.length > 100 ||
        typeof q.text !== "string" || q.text.length > 20000 ||
        !Array.isArray(q.options) || q.options.length > 40 ||
        !q.options.every((x) => typeof x === "string" && x.length <= 4000) ||
        typeof q.kind !== "string" || q.kind.length > 80) throw new Error("Invalid question.");
    return { id: q.id, question: q.text, options: q.options, type: q.kind.toLowerCase() };
  });
  if (JSON.stringify(mapped).length > 180000) throw new Error("This page has too much question text to send.");
  return mapped;
}
async function ask(settings, items, platform) {
  const labels = { googleform: "Google Forms", netacad: "NetAcad", wayground: "Wayground", custom: "Custom" };
  const system = "You answer quiz/exam questions. Platform: " + labels[platform] +
    '. Return ONLY JSON: {"answers":["text", ...]} with one entry per question in order. ' +
    "Multiple choice: copy exact options. Matching: 'A: option /// B: option'. Open-ended: one short answer.";
  const headers = { "Content-Type": "application/json" };
  if (settings.apiKey) headers.Authorization = "Bearer " + settings.apiKey;
  const res = await fetch(settings.endpoint.endpoint, {
    method: "POST", headers, redirect: "error", credentials: "omit",
    signal: AbortSignal.timeout(30000),
    body: JSON.stringify({
      model: settings.model, temperature: settings.temperature, max_tokens: settings.maxTokens,
      messages: [{ role: "system", content: system }, { role: "user", content: JSON.stringify(items) }],
    }),
  });
  if (!res.ok) throw new Error("Provider returned HTTP " + res.status + ".");
  const data = await res.json();
  const output = data?.choices?.[0]?.message?.content;
  if (typeof output !== "string" || output.length > 250000) throw new Error("Invalid provider response.");
  const raw = output.trim().replace(/^```(?:json)?\s*([\s\S]*?)\s*```$/i, "$1");
  let answers;
  try {
    const parsed = JSON.parse(raw);
    answers = Array.isArray(parsed) ? parsed : parsed?.answers;
  } catch { answers = raw.split("\n").map((line) => line.trim()).filter(Boolean); }
  if (!Array.isArray(answers)) throw new Error("Provider did not return a list of answers.");
  return items.map((x, i) => ({
    question_id: x.id, text: typeof answers[i] === "string" ? answers[i].slice(0, 12000) : "(no answer)", elapsed_ms: 0,
  }));
}
function platformFor(host, settings) {
  if (settings.platformMode !== "auto") return settings.platformOverride;
  if (/(^|\.)netacad\.com$/.test(host)) return "netacad";
  if (/(^|\.)(quizizz|wayground)\.com$/.test(host)) return "wayground";
  if (host === "docs.google.com") return "googleform";
  return "custom";
}
async function processPage(request, localShortcut = false) {
  const settings = await readSettings();
  if (localShortcut ? !settings.endpoint.loopback : request.approvedBase !== settings.endpoint.base) {
    throw new Error("Confirm the current provider in the extension popup.");
  }
  if (!await chrome.permissions.contains({ origins: [settings.endpoint.permission] })) {
    throw new Error("Allow the provider host in the popup first.");
  }
  const tab = await activeTab();
  if (!localShortcut && (tab.id !== request.tabId || tab.url !== request.tabUrl)) {
    throw new Error("The active tab changed; reopen the extension popup.");
  }
  if (IN_PROGRESS.has(tab.id)) throw new Error("This tab is already being processed.");
  IN_PROGRESS.add(tab.id);
  try {
    const [injection] = await chrome.scripting.executeScript({
      target: { tabId: tab.id }, files: ["content.js"],
    });
    const documentId = injection?.documentId;
    if (!documentId) throw new Error("Unable to confirm this tab's document.");
    const message = (body) => chrome.tabs.sendMessage(tab.id, body, { documentId });
    const extraction = await message({ action: "extractQuestions", url: tab.url });
    if (extraction?.error) throw new Error(extraction.error);
    const questions = sanitizeQuestions(extraction?.questions);
    if (!questions.length) return { ok: true, count: 0 };
    const platform = platformFor(new URL(tab.url).hostname, settings);
    const answers = await ask(settings, questions, platform);
    const placement = settings.placement === "platform-default" ?
      (platform === "custom" ? "edge" : "inline") : settings.placement;
    const rendered = await message({ action: "renderAnswers", runId: extraction.runId,
      platform, placement, edgeSide: settings.edgeSide, edgeWidth: settings.edgeWidth, answers });
    if (!rendered?.ok) throw new Error("Could not display the response on the original page.");
    return { ok: true, count: questions.length };
  } finally { IN_PROGRESS.delete(tab.id); }
}
async function handle(request) {
  if (request.action === "readProvider") {
    const config = await readSettings();
    const { apiKey, endpoint, ...values } = config;
    return { ...values, ok: true, baseUrl: endpoint.base, configured: !!apiKey };
  }
  if (request.action === "saveProvider") return saveSettings(request);
  if (request.action === "processPage") return processPage(request);
  return { error: "Unsupported request." };
}
chrome.runtime.onMessage.addListener((request, sender, reply) => {
  if (!popupSender(sender)) return false;
  handle(request || {}).then(reply, (e) => reply({ error: e.message || "Unable to process the page." }));
  return true;
});
chrome.commands.onCommand.addListener((command) => {
  if (command === "answer-page") processPage({}, true).catch(() => {});
});
chrome.runtime.onInstalled.addListener(() => { ready().catch(() => {}); });
chrome.runtime.onStartup.addListener(() => { ready().catch(() => {}); });
chrome.storage.onChanged.addListener((updates, area) => {
  if (area === "sync" && LEGACY_KEYS.some((key) => updates[key]?.newValue !== undefined)) {
    (async () => { await ready(); await chrome.storage.sync.remove(LEGACY_KEYS); })().catch(() => {});
  }
});
