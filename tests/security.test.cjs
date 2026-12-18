const { readFileSync } = require("node:fs");
const { join } = require("node:path");
const vm = require("node:vm");
const assert = require("node:assert/strict");
const { test } = require("node:test");
const read = (file) => readFileSync(join(__dirname, "..", file), "utf8");
const worker = (source, synced, local, stub = {}) => {
  const requests = [];
  function area(state) {
    return {
      async setAccessLevel({ accessLevel }) { assert.equal(accessLevel, "TRUSTED_CONTEXTS"); },
      async get(keys) {
        const result = {};
        for (const key of Array.isArray(keys) ? keys : [keys]) {
          if (Object.hasOwn(state, key)) result[key] = state[key];
        }
        return result;
      },
      async set(value) { Object.assign(state, value); },
      async remove(keys) { for (const key of [].concat(keys)) delete state[key]; },
    };
  }
  let receive;
  const noopEvent = { addListener() {} };
  const chrome = {
    runtime: { id: "ext", getURL: (p) => "chrome-extension://ext/" + p,
      onMessage: { addListener(fn) { receive = fn; } }, onInstalled: noopEvent, onStartup: noopEvent },
    storage: { local: area(local), sync: area(synced), onChanged: noopEvent },
    commands: { onCommand: noopEvent }, ...stub,
  };
  vm.runInNewContext(source, { chrome, URL, AbortSignal, console, importScripts() {},
    async fetch(url, init) {
      requests.push({ url, init });
      return { ok: true, json: async () => ({
        candidates: [{ content: { parts: [{ text: "Blue" }] } }],
        choices: [{ message: { content: '{"answers":["Blue"]}' } }],
      }) };
    },
  });
  const popup = { id: "ext", url: chrome.runtime.getURL("popup.html") };
  return { requests, popup, send(message, sender = popup) {
    return new Promise((resolve) => { if (!receive(message, sender, resolve)) resolve(undefined); });
  } };
};

const source = read("extension/provider-config.js").replace(/^export /gm, "") + "\n" +
  read("extension/background.js").replace(/^import .*;\n/, "");
const tab = { id: 3, url: "https://example.com/quiz" };
const base = "https://model.example.com/v1";
const common = { action: "processPage", approvedBase: base, tabId: tab.id, tabUrl: tab.url };
function chromeStub({ granted = true } = {}) {
  const messages = [];
  return { messages,
    permissions: { contains: async () => granted, remove: async () => true },
    tabs: { query: async () => [tab], sendMessage: async (_id, request, opts) => {
      assert.equal(opts.documentId, "original-document");
      messages.push(request);
      return request.action === "extractQuestions" ? {
        questions: [{ id: "q1", kind: "choice", text: "Which color?", options: ["Blue"] }], runId: "run1",
      } : { ok: true };
    } },
    scripting: { executeScript: async ({ target }) => {
      assert.deepEqual(Object.keys(target), ["tabId"]);
      return [{ documentId: "original-document" }];
    } },
  };
}
test("keeps secrets local, sends from the worker and renders only in the original document", async () => {
  const synced = { apiKey: "example_key", baseUrl: base, model: "example-model" };
  const state = {};
  const stub = chromeStub();
  const app = worker(source, synced, state, stub);
  const cfg = await app.send({ action: "readProvider" });
  assert.equal(cfg.configured, true);
  assert.equal(cfg.apiKey, undefined);
  assert.equal(synced.apiKey, undefined);
  assert.equal(state.localProvider.apiKey, "example_key");
  const result = await app.send(common);
  assert.equal(result.count, 1);
  assert.equal(stub.messages.length, 2);
  assert.equal(stub.messages[1].answers[0].text, "Blue");
  assert.equal(app.requests[0].url, base + "/chat/completions");
  assert.equal(app.requests[0].init.headers.Authorization, "Bearer example_key");
  assert.equal(app.requests[0].init.redirect, "error");
});
test("checks popup identity and explicit matching provider access before it reads the page", async () => {
  const stub = chromeStub({ granted: false });
  const app = worker(source, {}, { localProvider: { baseUrl: base } }, stub);
  assert.equal(await app.send(common, { id: "ext", tab, url: tab.url }), undefined);
  assert.match((await app.send(common)).error, /Allow the provider/);
  assert.match((await app.send({ ...common, approvedBase: "https://other.example.com/v1" })).error, /Confirm/);
  assert.equal(stub.messages.length, 0);
  assert.equal(app.requests.length, 0);
});
test("rejects plaintext remote settings and does not re-use a key at a different provider", async () => {
  const state = { localProvider: { baseUrl: base, apiKey: "current_key" } };
  const app = worker(source, { apiKey: "old_key" }, state, chromeStub());
  const save = { action: "saveProvider", model: "example-model", apiKey: "" };
  assert.match((await app.send({ ...save, baseUrl: "http://model.example.com/v1" })).error, /Use HTTPS/);
  assert.equal((await app.send({ ...save, baseUrl: "http://127.0.0.1:1234/v1" })).ok, true);
  assert.equal(state.localProvider.apiKey, "");
});
