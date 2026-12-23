// Executed only by browser_fixture::browser_sign_in on its isolated desktop.
// All HTTPS responses are local Playwright fixtures. No account is real.
const fs = require("node:fs");
const path = require("node:path");
const assert = require("node:assert/strict");
const { setTimeout: pause } = require("node:timers/promises");
const base = process.env.LOCALAPPDATA;
const root = path.resolve(__dirname, "../..");
const profiles = path.join(root, "target", "profiles");
assert.equal(path.dirname(base).toLowerCase(), profiles.toLowerCase());
assert.match(path.basename(base), /^test-[\da-f]+$/);
const log = (value) => fs.appendFileSync(path.join(base, "browser.log"), String(value) + "\n", "utf8");
const output = path.join(root, "output", "playwright");
const WAIT_MS = 7500;
const STARTUP_MS = 15000;
const MAX_ERROR = 1500;
const POLL_MS = 50;
const DRAW_MS = 320;
const MENU_OFFSET = 80;
const HALF = 0.5;
const ORIGIN = "https://login.keyfold.test";
const OTHER = "https://login.keyfold.test:9443";
const SECOND = "https://second.keyfold.test";
const CONTROLLED_SITES = [ORIGIN, SECOND];
const VIEWPORT = { width: 980, height: 700 };
const UI_WIDTH = 354;
const WORKER = "chrome-extension://dghbgahlgcmklleckcfclafjhefkmddd/worker.js";
const EMULATED_FIELD = "div[popover=manual]";
const USER = '<input id="who" type="email" autocomplete="username" placeholder="name@example.test">';
const PASSWORD = '<input id="pass" type="password" autocomplete="current-password">';
const FORM =
  "<form><label>邮箱</label>" +
  USER +
  "<label>密码</label>" +
  PASSWORD +
  '<button type="submit">登录</button></form>';
const DEMO = (fragment) => `<!doctype html><html lang="zh-CN"><head><meta charset="utf-8">
  <title>本地登录示例</title><style>
  body{background:#f2f5fa;color:#142746;font:15px "Segoe UI","Microsoft YaHei UI";display:grid;place-items:start center;padding:46px;margin:0}
  main{width:358px;background:white;padding:32px 38px 45px;border-radius:22px;border:1px solid #dce3ed}
  h1{font-size:24px;margin:6px 0 20px}small{color:#7584a1;letter-spacing:1px}
  label{display:block;margin:18px 0 8px}input,button{font:inherit;height:44px;padding:0 12px;width:100%;box-sizing:border-box;border:1px solid #dce2ef;border-radius:10px}
  button{margin-top:26px;background:#223963;color:white}input:focus{outline:2px solid #4969ea}
  </style></head><body><main><small>KEYFOLD · 测试站点</small><h1>登录工作区</h1>${fragment}</main>
  <script>window.submissions=0;document.addEventListener("submit",event=>{event.preventDefault();submissions++});</script></body></html>`;
const fixtures = new Map([
  ["/login", FORM],
  ["/username", "<form>" + USER + "</form>"],
  ["/password", "<form>" + PASSWORD + "</form>"],
  ["/signup", "<form>" + USER + '<input id="pass" type="password" autocomplete="new-password"></form>'],
  ["/foreign", '<form action="https://other.keyfold.test">' + USER + PASSWORD + "</form>"],
  [
    "/named",
    '<form action="https://other.keyfold.test">' +
      USER +
      PASSWORD +
      '<input name="action" type="hidden"></form>',
  ],
  [
    "/alternate",
    "<form>" + USER + PASSWORD + '<button formaction="https://other.keyfold.test">登录</button></form>',
  ],
  ["/frame", '<iframe src="/login"></iframe>'],
  ["/many", "<form>" + USER + PASSWORD + '<input type="password"></form>'],
  ["/hidden", "<form>" + USER + '<input id="pass" type="password" hidden></form>'],
  ["/otp", '<form><input id="who" autocomplete="one-time-code" type="text"></form>'],
]);
let context;

async function desktop(name) {
  const file = (suffix) => path.join(base, name + "." + suffix);
  fs.writeFileSync(file("request"), "request");
  const end = Date.now() + WAIT_MS;
  while (!fs.existsSync(file("done")) && Date.now() < end) await pause(POLL_MS);
  assert.ok(fs.existsSync(file("done")), name + " timeout");
  fs.unlinkSync(file("done"));
}

async function start(dir, profileName) {
  const { chromium } = require("playwright");
  const channel = process.env.KEYFOLD_TEST_BROWSER || "chromium";
  log("browser=" + channel + " profile=" + profileName);
  const env = { ...process.env };
  // Edge resolves Windows known folders before creating its own profile.
  for (const [key, subdir] of Object.entries({
    APPDATA: "AppData/Roaming",
    LOCALAPPDATA: "AppData/Local",
    TEMP: "Temp",
    TMP: "Temp",
  })) {
    env[key] = path.join(base, subdir);
    fs.mkdirSync(env[key], { recursive: true });
  }
  context = await chromium.launchPersistentContext(path.join(base, profileName), {
    channel,
    env,
    headless: true,
    viewport: VIEWPORT,
    locale: "zh-CN",
    timeout: STARTUP_MS,
    ignoreDefaultArgs: ["--disable-extensions"],
    args: [
      "--disable-extensions-except=" + dir,
      "--load-extension=" + dir,
      "--disable-background-networking",
      "--disable-sync",
      "--no-first-run",
    ],
  });
  context.setDefaultTimeout(WAIT_MS);
  log("started " + context.browser().version());
  await context.route("https://**/*", (route) => {
    const url = new URL(route.request().url());
    const fragment = fixtures.get(url.pathname);
    if (!url.hostname.endsWith(".keyfold.test") || !fragment) return route.abort();
    return route.fulfill({ status: 200, contentType: "text/html; charset=utf-8", body: DEMO(fragment) });
  });
  const sw =
    context.serviceWorkers()[0] || (await context.waitForEvent("serviceworker", { timeout: WAIT_MS }));
  assert.equal(sw.url(), WORKER);
  const pop = await context.newPage();
  const problems = [];
  pop.on("pageerror", (e) => problems.push(e.message));
  await pop.setViewportSize({ width: UI_WIDTH, height: VIEWPORT.height });
  await pop.goto(new URL("popup.html", WORKER).href);
  await pop.waitForFunction(() => document.getElementById("state").textContent !== "正在连接");
  log("initial=" + (await pop.locator("#state").textContent()));
  assert.equal(await pop.locator("#state").getAttribute("data-status"), "unpaired");
  return { pop, problems };
}

async function test() {
  fs.mkdirSync(output, { recursive: true });
  const release = path.join(root, "dist", "extension");
  const product = await start(release, "unmodified");
  const installed = await product.pop.evaluate(async () => ({
    origins: (await chrome.permissions.getAll()).origins ?? [],
    scripts: (await chrome.scripting.getRegisteredContentScripts()).length,
    storageKeys: Object.keys(await chrome.storage.local.get(null)),
  }));
  assert.deepEqual(installed, { origins: [], scripts: 0, storageKeys: ["keyfoldClient"] });
  assert.deepEqual(product.problems, []);
  await context.close();
  context = null;
  log("unmodified release: native connection, zero site grants, zero content scripts");

  // Grant only reserved fixture hosts at install time in this disposable
  // copy. Real builds request each site's permission from a toolbar click.
  const dir = path.join(base, "extension");
  fs.cpSync(release, dir, { recursive: true });
  const manifest = path.join(dir, "manifest.json");
  const extension = JSON.parse(fs.readFileSync(manifest, "utf8"));
  extension.host_permissions = CONTROLLED_SITES.map((url) => url + "/*");
  fs.writeFileSync(manifest, JSON.stringify(extension));
  const { pop, problems } = await start(dir, "browser-data");
  await pop.locator("body").screenshot({ path: path.join(output, "pair.png") });
  await pop.getByRole("button", { name: "连接 Keyfold" }).click();
  await pop.locator('[data-status="pending"]').waitFor();
  await desktop("approve");
  await pop.getByRole("button", { name: "刷新连接" }).click();
  await pop.locator('[data-status="ready"]').waitFor();
  log("connected through native messaging");
  const page = await context.newPage();
  page.on("pageerror", (e) => problems.push(e.message));
  const goto = async (route = "/login", site = ORIGIN) => {
    await page.goto(site + route);
    await page.bringToFront();
  };
  const menu = page.locator(EMULATED_FIELD);
  await goto();
  await page.locator("#who").click();
  await pause(DRAW_MS);
  assert.equal(await menu.count(), 0);
  log("disabled before exact registration");
  await pop.getByRole("button", { name: "刷新连接" }).click();
  await pop.getByRole("button", { name: "为此网站启用" }).waitFor();
  await pop.locator("body").screenshot({ path: path.join(output, "grant.png") });
  await pop.getByRole("button", { name: "为此网站启用" }).click();
  await pop.getByText("已启用此网站", { exact: true }).waitFor();
  await pop.locator("body").screenshot({ path: path.join(output, "enabled.png") });
  log("enabled through toolbar");
  await desktop("background");
  await goto();
  const startMenu = performance.now();
  await page.locator("#who").click();
  await menu.waitFor();
  log("click_to_visible_ms=" + (performance.now() - startMenu).toFixed(1));
  assert.equal(await page.locator("#pass").inputValue(), "");
  assert.equal(await page.locator("#who").inputValue(), "");
  assert.equal(await menu.evaluate((value) => value.shadowRoot === null), true);
  await page.screenshot({ path: path.join(output, "picker.png") });
  const bounds = await menu.boundingBox();
  const startFill = performance.now();
  await page.mouse.click(bounds.x + bounds.width * HALF, bounds.y + MENU_OFFSET);
  await page.waitForFunction(() => document.getElementById("pass").value !== "");
  log("choose_to_filled_ms=" + (performance.now() - startFill).toFixed(1));
  assert.equal(await page.locator("#who").inputValue(), "river@example.test");
  assert.ok((await page.locator("#pass").inputValue()) === "sample-only.pw.1", "incorrect password");
  assert.equal(await page.evaluate(() => window.submissions), 0);
  log("explicit pointer choice filled one account without submit");
  await goto();
  await page.locator("#pass").click();
  await menu.waitFor();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  await page.waitForFunction(() => document.getElementById("who").value !== "");
  assert.equal(await page.locator("#who").inputValue(), "team@example.test");
  assert.ok(
    (await page.locator("#pass").inputValue()) === "sample-only.pw.2",
    "incorrect second account",
  );
  assert.equal(await page.evaluate(() => window.submissions), 0);
  log("keyboard choice + no submit");
  await desktop("hidden");
  const opener = await context.newPage();
  await opener.goto(new URL("popup.html", WORKER).href);
  await opener.locator('[data-status="ready"]').waitFor();
  await opener.getByRole("button", { name: "打开桌面端" }).click();
  await desktop("visible");
  if (!opener.isClosed()) await opener.close();
  log("two fills stayed in background, toolbar restored the desktop");
  const stored = await pop.evaluate(async () => Object.keys(await chrome.storage.local.get(null)));
  assert.deepEqual(stored, ["keyfoldClient"]);
  assert.deepEqual(await pop.evaluate(async () => Object.keys(await chrome.storage.sync.get(null))), []);
  log("no credentials in extension local or sync storage");
  await goto();
  await page.evaluate(() => {
    const input = document.getElementById("who");
    input.focus();
    input.click();
  });
  await pause(DRAW_MS);
  assert.equal(await menu.count(), 0);
  await page.keyboard.press("Tab");
  await menu.waitFor();
  await page.evaluate(() => (document.querySelector("form").action = "https://other.keyfold.test"));
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  await menu.waitFor({ state: "detached" });
  assert.equal(await page.locator("#who").inputValue(), "");
  assert.equal(await page.locator("#pass").inputValue(), "");
  assert.equal(await page.evaluate(() => window.submissions), 0);
  await goto();
  await page.locator("#who").click();
  await menu.waitFor();
  await page.evaluate(() =>
    document.getElementById("who").addEventListener("input", () => {
      document.getElementById("pass").type = "text";
    }),
  );
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  await page.waitForFunction(() => document.getElementById("pass").type === "text");
  assert.equal(await page.locator("#pass").inputValue(), "");
  log("synthetic clicks, changed destinations and input-time password replacement blocked");
  await goto("/username");
  await page.locator("#who").click();
  await menu.waitFor();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  await page.waitForFunction(() => document.getElementById("who").value !== "");
  assert.equal(await page.locator("#who").inputValue(), "river@example.test");
  log("username-only step");
  await goto("/password");
  await page.locator("#pass").click();
  await menu.waitFor();
  await page.keyboard.press("Escape");
  await menu.waitFor({ state: "detached" });
  assert.equal(await page.locator("#pass").inputValue(), "");
  await page.locator("#pass").click();
  await menu.waitFor();
  await page.keyboard.type("local");
  await menu.waitFor({ state: "detached" });
  log("escape + typing dismiss");
  for (const route of ["/signup", "/foreign", "/named", "/alternate", "/many", "/hidden", "/otp"]) {
    await goto(route);
    await page.locator("#who").click();
    await pause(DRAW_MS);
    assert.equal(await menu.count(), 0, route);
  }
  await goto("/frame");
  await page.frameLocator("iframe").locator("#who").click();
  await pause(DRAW_MS);
  assert.equal(await page.frameLocator("iframe").locator(EMULATED_FIELD).count(), 0);
  await goto("/login", OTHER);
  await page.locator("#who").click();
  await pause(DRAW_MS);
  assert.equal(await menu.count(), 0);
  await goto("/login", SECOND);
  await page.locator("#who").click();
  await pause(DRAW_MS);
  assert.equal(await menu.count(), 0);
  log("no registration, cross-origin action, ambiguous, hidden, OTP, iframe or other-port suggestions");
  await goto();
  await page.locator("#pass").click();
  await menu.waitFor();
  await desktop("background");
  await desktop("lock");
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  await pause(DRAW_MS);
  assert.equal(await page.locator("#pass").inputValue(), "");
  await page.screenshot({ path: path.join(output, "locked.png") });
  await desktop("hidden");
  const locked = await pop.evaluate(() => chrome.runtime.sendMessage({ action: "open" }));
  assert.equal(locked.status, "locked");
  await desktop("visible");
  await desktop("unlock");
  await goto();
  await page.locator("#pass").click();
  await menu.waitFor();
  await page.keyboard.press("Escape");
  log("session lock invalidated the pending fill");
  await pop.getByRole("button", { name: "停用此网站" }).click();
  await pop.getByRole("button", { name: "为此网站启用" }).waitFor();
  await page.locator("#who").click();
  await pause(DRAW_MS);
  assert.equal(await menu.count(), 0);
  await goto();
  await page.locator("#who").click();
  await pause(DRAW_MS);
  assert.equal(await menu.count(), 0);
  assert.deepEqual(problems, []);
  log("revocation + no page errors");
  await desktop("close");
  const query = (action) => pop.evaluate((action) => chrome.runtime.sendMessage({ action }), action);
  assert.equal((await query("status")).status, "offline");
  assert.equal((await query("open")).status, "opened");
  const deadline = Date.now() + WAIT_MS;
  while (Date.now() < deadline && (await query("status")).status !== "locked") await pause(POLL_MS);
  await pause(DRAW_MS);
  assert.equal((await query("status")).status, "locked");
  log("explicit offline launch opens only the locked desktop");
  await context.close();
  context = null;
  await desktop("finish");
  log("browser and desktop close independently");
}

test().then(
  () => process.exit(0),
  async (error) => {
    log("failed=" + String(error.message).split("\n")[0].slice(0, MAX_ERROR));
    if (context) await context.close();
    process.exit(1);
  },
);
