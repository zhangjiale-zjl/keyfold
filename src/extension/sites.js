// Chromium host grants are host-wide. A separate, persistent registration
// ID for each exact origin makes the effective permission port-specific.
const PREFIX = "keyfold-";
const HEX_RADIX = 16;
const BYTE_WIDTH = 2;
const HTTPS = "https:";

export function hex(bytes) {
  return Array.from(bytes, (byte) => byte.toString(HEX_RADIX).padStart(BYTE_WIDTH, "0")).join("");
}

export async function digest(text) {
  const hash = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(text));
  return hex(new Uint8Array(hash));
}

export function siteOf(text) {
  const url = typeof text === "string" ? URL.parse(text) : null;
  if (
    !url ||
    url.protocol !== HTTPS ||
    url.username ||
    url.password ||
    url.hostname.endsWith(".") ||
    url.hostname.includes("*")
  )
    return null;
  return { origin: url.origin, host: url.host, pattern: "https://" + url.hostname + "/*" };
}

async function registration(site) {
  return PREFIX + (await digest(site.origin));
}

export async function enabled(site) {
  const id = await registration(site);
  const [permissions, scripts] = await Promise.all([
    chrome.permissions.contains({ origins: [site.pattern] }),
    chrome.scripting.getRegisteredContentScripts({ ids: [id] }),
  ]);
  return (
    permissions && scripts.some((script) => script.id === id && script.matches.includes(site.pattern))
  );
}

export async function enableSite(site, tabId) {
  if (!(await chrome.permissions.contains({ origins: [site.pattern] }))) return false;
  const id = await registration(site);
  if (!(await enabled(site))) {
    await chrome.scripting.registerContentScripts([
      {
        id,
        matches: [site.pattern],
        js: ["login.js"],
        allFrames: false,
        world: "ISOLATED",
        runAt: "document_idle",
        persistAcrossSessions: true,
      },
    ]);
  }
  const tab = await chrome.tabs.get(tabId);
  if (tab.active && siteOf(tab.url)?.origin === site.origin) {
    await chrome.scripting.executeScript({
      target: { tabId, frameIds: [0] },
      files: ["login.js"],
      world: "ISOLATED",
    });
  }
  return true;
}

export async function disableSite(site) {
  const id = await registration(site);
  await chrome.scripting.unregisterContentScripts({ ids: [id] });
  const scripts = await chrome.scripting.getRegisteredContentScripts();
  if (scripts.some((item) => item.matches.includes(site.pattern))) return "shared";
  const removed = await chrome.permissions.remove({ origins: [site.pattern] }).then(
    (ok) => ok,
    () => false,
  );
  if (removed || !(await chrome.permissions.contains({ origins: [site.pattern] }))) return "removed";
  return "retained";
}

export async function dropStaleGrants() {
  const scripts = await chrome.scripting.getRegisteredContentScripts();
  const invalid = [];
  for (const script of scripts) {
    if (
      script.id.startsWith(PREFIX) &&
      !(await chrome.permissions.contains({ origins: script.matches }))
    ) {
      invalid.push(script.id);
    }
  }
  if (invalid.length) await chrome.scripting.unregisterContentScripts({ ids: invalid });
}
