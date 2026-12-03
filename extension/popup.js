const KEYS = ["baseUrl","apiKey","model","platformMode","platformOverride","placement","edgeSide","edgeWidth","temperature","maxTokens"];
document.addEventListener("DOMContentLoaded", () => {
  const el = (id) => document.getElementById(id);
  const status = el("status");
  chrome.storage.sync.get(KEYS, (s) => {
    el("baseUrl").value = s.baseUrl || "http://127.0.0.1:20128/v1";
    el("apiKey").value = s.apiKey || "";
    el("model").value = s.model || "local-model";
    el("platformMode").value = s.platformMode || "auto";
    el("platformOverride").value = s.platformOverride || "custom";
    el("placement").value = s.placement || "platform-default";
    el("edgeSide").value = s.edgeSide || "right";
  });
  el("save").addEventListener("click", () => {
    chrome.storage.sync.set({
      baseUrl: el("baseUrl").value.trim(), apiKey: el("apiKey").value.trim(),
      model: el("model").value.trim(), platformMode: el("platformMode").value,
      platformOverride: el("platformOverride").value, placement: el("placement").value,
      edgeSide: el("edgeSide").value, edgeWidth: 360, temperature: 0.1, maxTokens: 1024,
    }, () => { status.textContent = "Saved."; setTimeout(() => status.textContent = "", 1800); });
  });
  el("process").addEventListener("click", () => {
    status.textContent = "Answering…";
    chrome.tabs.query({ active: true, currentWindow: true }, (tabs) => {
      if (!tabs[0]?.id) { status.textContent = "No tab."; return; }
      chrome.tabs.sendMessage(tabs[0].id, { action: "processPage" }, (r) => {
        status.textContent = r?.ok ? "Answers ready." : "Check page console.";
        setTimeout(() => status.textContent = "", 2500);
      });
    });
  });
});
