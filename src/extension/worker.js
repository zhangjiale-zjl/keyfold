import { digest, dropStaleGrants, enabled, hex, siteOf } from "./sites.js";

const NATIVE_HOST = "app.keyfold.vault";
const CLIENT_BYTES = 32;
const CODE_CHARS = 8;
const TICKET_MS = 30_000;
const MAX_DOCUMENTS = 8;
const TICKET_RE = /^[0-9a-f]{32}$/;
const CLIENT_RE = /^[0-9a-f]{64}$/;
const POPUP = chrome.runtime.getURL("popup.html");
const active = new Map();
const denied = Object.freeze({ status: "denied" });
const failure = Object.freeze({ status: "unavailable" });

async function profile() {
  await chrome.storage.local.setAccessLevel({ accessLevel: "TRUSTED_CONTEXTS" });
  const stored = await chrome.storage.local.get("keyfoldClient");
  if (CLIENT_RE.test(stored.keyfoldClient)) return stored.keyfoldClient;
  const id = hex(crypto.getRandomValues(new Uint8Array(CLIENT_BYTES)));
  await chrome.storage.local.set({ keyfoldClient: id });
  return id;
}

const identity = profile();
chrome.permissions.onRemoved.addListener(() => {
  active.clear();
  void dropStaleGrants();
});
chrome.runtime.onInstalled.addListener(() => {
  void dropStaleGrants();
});
chrome.runtime.onStartup.addListener(() => {
  void dropStaleGrants();
});
chrome.tabs.onRemoved.addListener((tabId) => active.delete(tabId));
chrome.tabs.onUpdated.addListener((tabId, change) => {
  if (change.status === "loading" || change.url) active.delete(tabId);
});

function native(message) {
  return chrome.runtime.sendNativeMessage(NATIVE_HOST, message).then(
    (response) => (response && typeof response.status === "string" ? response : failure),
    () => failure,
  );
}

async function popup(message) {
  if (message.action === "open") return native({ action: "open" });
  if (message.action !== "pair" && message.action !== "status") return denied;
  const client = await identity;
  const result = await native({ action: message.action, client });
  const code = (await digest(client)).slice(0, CODE_CHARS).toUpperCase();
  return { status: result.status, code };
}

// Browser-supplied context is authoritative. A page never supplies an
// origin, a form action URL, a database ID, or the profile token.
async function context(sender) {
  const site = siteOf(sender.url);
  if (
    !site ||
    sender.origin !== site.origin ||
    !sender.tab ||
    sender.tab.incognito ||
    sender.frameId !== 0 ||
    !sender.documentId ||
    sender.documentLifecycle !== "active"
  )
    return null;
  const tab = await chrome.tabs.get(sender.tab.id);
  if (
    !tab.active ||
    tab.discarded ||
    tab.pendingUrl ||
    siteOf(tab.url)?.origin !== site.origin ||
    !(await enabled(site))
  )
    return null;
  return site;
}

async function page(message, sender) {
  const site = await context(sender);
  if (!site) return denied;
  if (message.action === "check") return { status: "enabled" };
  const tabId = sender.tab.id;
  const documentId = sender.documentId;
  const origin = site.origin;
  if (message.action === "open") return native({ action: "open" });
  const client = await identity;
  if (message.action === "list" && ["login", "username"].includes(message.mode)) {
    active.delete(tabId);
    const result = await native({ action: "list", client, origin, mode: message.mode });
    if (result.status !== "choices" || !Array.isArray(result.choices)) return { status: result.status };
    if (!(await context(sender))) return denied;
    const choices = result.choices
      .filter((choice) => TICKET_RE.test(choice.ticket))
      .map(({ ticket, username, title }) => ({ ticket, username, title }));
    if (active.size >= MAX_DOCUMENTS) active.delete(active.keys().next().value);
    active.set(tabId, {
      origin,
      documentId,
      expires: Date.now() + TICKET_MS,
      mode: message.mode,
      tickets: new Set(choices.map((choice) => choice.ticket)),
    });
    return { status: "choices", choices, more: result.more === true };
  }
  if (message.action === "fill") {
    const selection = active.get(tabId);
    active.delete(tabId);
    if (
      !selection ||
      selection.expires <= Date.now() ||
      selection.origin !== origin ||
      selection.documentId !== documentId ||
      !selection.tickets.has(message.ticket)
    ) {
      return { status: "expired" };
    }
    const result = await native({ action: "fill", client, origin, ticket: message.ticket });
    if (result.status !== "filled") return { status: result.status };
    if (!(await context(sender))) return denied;
    if (selection.mode === "username") return { status: "filled", username: result.username };
    return { status: "filled", username: result.username, password: result.password };
  }
  return denied;
}

chrome.runtime.onMessage.addListener((message, sender, respond) => {
  if (sender.id !== chrome.runtime.id || !message || typeof message.action !== "string") {
    respond(denied);
    return false;
  }
  const request = sender.url === POPUP ? popup(message) : page(message, sender);
  request.then(respond, () => respond(failure));
  return true;
});
