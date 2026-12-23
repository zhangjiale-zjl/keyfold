import { disableSite, enableSite, enabled, siteOf } from "./sites.js";

const byId = (id) => document.getElementById(id);
const state = byId("state");
const category = byId("category");
const heading = byId("title");
const message = byId("message");
const primary = byId("primary");
const remove = byId("remove");
const pair = byId("pair");
const desktop = byId("desktop");
const refresh = byId("refresh");
const send = (action) => chrome.runtime.sendMessage({ action });
const statuses = {
  ready: "已连接",
  unpaired: "待连接",
  pending: "等待确认",
  offline: "未启动",
  locked: "已锁定",
  busy: "暂时忙碌",
  opened: "正在打开",
  unavailable: "未连接",
};

function failed() {
  state.dataset.status = "unavailable";
  state.textContent = statuses.unavailable;
  category.textContent = "本机连接";
  heading.textContent = "需要连接桌面端";
  message.textContent = "请检查 Keyfold 的本机通信注册，确认已加载配套版本的扩展，再点击刷新。";
  pair.hidden = true;
  primary.hidden = true;
  primary.disabled = false;
}

function task(run) {
  desktop.disabled = true;
  primary.disabled = true;
  remove.disabled = true;
  refresh.disabled = true;
  return Promise.resolve()
    .then(run)
    .then(
      () => {
        desktop.disabled = false;
        primary.disabled = false;
        remove.disabled = false;
        refresh.disabled = false;
      },
      () => {
        failed();
        desktop.disabled = false;
        refresh.disabled = false;
        remove.disabled = false;
      },
    );
}

async function openDesktop() {
  const response = await send("open");
  if (!["locked", "opened"].includes(response.status)) {
    failed();
    return;
  }
  window.close();
}

function action(label, run) {
  primary.hidden = false;
  primary.textContent = label;
  primary.onclick = () => task(run);
}

function allow(site, tabId) {
  primary.hidden = false;
  primary.textContent = "为此网站启用";
  primary.onclick = () => {
    // The permission request must run synchronously inside the toolbar click.
    const grant = chrome.permissions.request({ origins: [site.pattern] });
    void task(async () => {
      if (!(await grant)) {
        message.textContent = "未授权此网站。你随时可以重新启用。";
        return;
      }
      if (!(await enableSite(site, tabId))) {
        message.textContent = "网站权限不可用，请检查浏览器设置或刷新后重试。";
        return;
      }
      await render();
    });
  };
}

async function disconnect(site, tab) {
  const permission = await disableSite(site);
  await chrome.tabs
    .sendMessage(tab.id, { action: "disabled", origin: site.origin }, { frameId: 0 })
    .then(
      () => undefined,
      () => undefined,
    );
  await render();
  if (permission === "retained") {
    message.textContent = "已停用填充。浏览器仍保留此网站的访问权限，可在扩展管理中调整。";
  } else if (permission === "shared") {
    message.textContent = "已停用此地址。这个主机的其他端口仍有单独授权。";
  }
}

async function render() {
  const [tab] = await chrome.tabs.query({ active: true, currentWindow: true });
  const site = tab && !tab.incognito && siteOf(tab.url);
  const allowed = site && (await enabled(site));
  const info = await send("status");
  state.textContent = statuses[info.status] || "未连接";
  state.dataset.status = info.status;
  category.textContent = "本机连接";
  pair.hidden = true;
  primary.hidden = true;
  remove.hidden = !allowed;
  if (allowed) remove.onclick = () => task(() => disconnect(site, tab));

  if (info.status === "locked" || info.status === "offline") {
    heading.textContent = info.status === "locked" ? "密钥库已锁定" : "打开本机密钥库";
    message.textContent = "请在 Keyfold 桌面窗口中解锁，再回到这个网站。扩展不会询问主密码。";
    action("打开 Keyfold", openDesktop);
    return;
  }
  if (info.status === "unpaired" || info.status === "pending") {
    const pending = info.status === "pending";
    heading.textContent = pending ? "请在桌面端确认" : "连接此浏览器";
    message.textContent = "记住下方连接码，在 Keyfold 桌面端核对后允许。连接只对当前浏览器配置有效。";
    byId("code").textContent = info.code;
    pair.hidden = false;
    if (pending) action("我已确认，刷新状态", render);
    else
      action("连接 Keyfold", async () => {
        const result = await send("pair");
        if (result.status === "busy") {
          message.textContent = "请先关闭 Keyfold 中打开的对话框，再发起配对。";
          return;
        }
        await render();
      });
    return;
  }
  if (info.status !== "ready") {
    failed();
    return;
  }
  if (!site) {
    category.textContent = "网页登录";
    heading.textContent = "请选择 HTTPS 网站";
    message.textContent = "打开目标网站的登录页，再从工具栏点开 Keyfold。每个网站都需要单独授权。";
    return;
  }
  category.textContent = allowed ? "已启用此网站" : "当前网站";
  heading.textContent = site.host;
  if (allowed) {
    message.textContent = "点击登录框即可选择账号。在桌面端的密码条目里填写登录账号和此网站即可匹配。";
  } else {
    message.textContent = "允许 Keyfold 在此网站识别登录框。仅显示与上方地址精确匹配的账号。";
    allow(site, tab.id);
  }
}

desktop.onclick = () => task(openDesktop);
refresh.onclick = () => task(render);
void task(render);
