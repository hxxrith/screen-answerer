import { parseProvider } from "./provider-config.js";

document.addEventListener("DOMContentLoaded", async () => {
  const el = (id) => document.getElementById(id);
  const status = el("status");
  const process = el("process");
  const sendLabel = el("providerStatus");
  const fields = ["baseUrl", "model", "platformMode", "platformOverride", "placement", "edgeSide"];
  let savedBase;
  let current;
  function refreshLabel() {
    sendLabel.textContent = savedBase && current?.url ?
      "Send extracted questions from " + new URL(current.url).host + " to " + new URL(savedBase).host + "." : "";
    process.disabled = !savedBase || !current?.url || el("baseUrl").value.trim() !== savedBase;
  }
  try {
    [current] = await chrome.tabs.query({ active: true, currentWindow: true });
    if (!/^https?:\/\//.test(current?.url || "")) current = null;
    const init = await chrome.runtime.sendMessage({ action: "readProvider" });
    if (!init?.ok) throw new Error(init?.error || "Unable to read settings.");
    for (const key of fields) el(key).value = init[key];
    savedBase = init.baseUrl;
    if (init.configured) el("apiKey").placeholder = "Key saved on this device";
    refreshLabel();
  } catch (error) { status.textContent = error.message; }
  el("baseUrl").addEventListener("input", refreshLabel);
  el("save").addEventListener("click", async () => {
    try {
      const response = await chrome.runtime.sendMessage({ action: "saveProvider",
        ...Object.fromEntries(fields.map((key) => [key, el(key).value.trim()])),
        apiKey: el("apiKey").value.trim(),
      });
      if (!response?.ok) throw new Error(response?.error || "Unable to save settings.");
      if (el("apiKey").value.trim()) el("apiKey").placeholder = "Key saved on this device";
      else if (savedBase !== response.baseUrl) el("apiKey").placeholder = "API key (blank for local)";
      el("apiKey").value = "";
      el("baseUrl").value = savedBase = response.baseUrl;
      refreshLabel();
      status.textContent = "Saved on this device.";
    } catch (error) { status.textContent = error.message; }
  });
  process.addEventListener("click", async () => {
    if (process.disabled) return;
    process.disabled = true;
    try {
      const provider = parseProvider(savedBase);
      // Called directly in the popup click handler to retain Chrome's user gesture.
      if (!await chrome.permissions.request({ origins: [provider.permission] })) {
        throw new Error("Provider access was declined.");
      }
      status.textContent = "Sending extracted questions…";
      const result = await chrome.runtime.sendMessage({ action: "processPage",
        approvedBase: provider.base, tabId: current.id, tabUrl: current.url });
      if (!result?.ok) throw new Error(result?.error || "Unable to process this tab.");
      status.textContent = result.count ? "Answers ready." : "No questions found.";
    } catch (error) { status.textContent = error.message; }
    finally { refreshLabel(); }
  });
});
