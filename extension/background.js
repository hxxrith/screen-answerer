chrome.commands.onCommand.addListener((command) => {
  if (command !== "answer-page") return;
  chrome.tabs.query({ active: true, currentWindow: true }, (tabs) => {
    if (tabs[0]?.id) chrome.tabs.sendMessage(tabs[0].id, { action: "processPage" }, () => void chrome.runtime.lastError);
  });
});

chrome.runtime.onMessage.addListener((req, sender, reply) => {
  if (req.action === "broadcast") {
    if (sender.tab?.id) {
      chrome.tabs.sendMessage(sender.tab.id, { action: "processPage" }, () => void chrome.runtime.lastError);
    }
    reply({ ok: true });
  }
  return false;
});
