// Runs in an isolated world, only on explicitly enabled HTTPS sites.
// No form values are included in messages from this script.
(() => {
  "use strict";
  if (
    window.top !== window ||
    location.protocol !== "https:" ||
    globalThis.__keyfoldInstalled ||
    !window.isSecureContext
  )
    return;
  Object.defineProperty(globalThis, "__keyfoldInstalled", { value: true });

  const ORIGIN = location.origin;
  const MIN_WIDTH = 46;
  const MIN_HEIGHT = 14;
  const PANEL_WIDTH = 332;
  const GAP = 8;
  const SAFE = 12;
  const MIN_SPACE = 116;
  const PANEL_MS = 20_000;
  const KEYBOARD_FOCUS_MS = 800;
  const FEEDBACK_MS = 2600;
  const HALF = 0.5;
  const STEP = 1;
  const ESCAPE = "Escape";
  const USER_HINT = /user|e[-_ ]?mail|login|account|identifier|phone|用户名|邮箱|账号|帐号|手机/iu;
  const UNSAFE_HINT =
    /new[-_ ]?pass|confirm|repeat|register|sign[-_ ]?up|reset[-_ ]?pass|changing|otp|one[-_ ]?time|verification|captcha|credit[-_ ]?card|search|注册|新密码|重复|确认密码|验证码|动态码/iu;
  const SKIP_TOKENS = new Set(["new-password", "one-time-code", "cc-number", "cc-csc"]);
  const USER_TYPES = new Set(["email", "text", "tel"]);
  const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set;
  const formAction = Object.getOwnPropertyDescriptor(HTMLFormElement.prototype, "action").get;
  const formControls = Object.getOwnPropertyDescriptor(HTMLFormElement.prototype, "elements").get;
  let current = null;
  let tabUntil = 0;
  let interaction = 0;

  function hints(input) {
    return [input.id, input.name, input.placeholder, input.getAttribute("aria-label")].join(" ");
  }

  function tokens(input) {
    return (input.autocomplete || "").toLowerCase().split(/\s+/u);
  }

  function writable(input) {
    return (
      input instanceof HTMLInputElement &&
      input.isConnected &&
      !input.matches(":disabled, [readonly]") &&
      !input.closest("[inert], [hidden], [aria-hidden=true]") &&
      input.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true }) &&
      !tokens(input).some((token) => SKIP_TOKENS.has(token)) &&
      !UNSAFE_HINT.test(hints(input))
    );
  }

  function visible(input) {
    if (!writable(input)) return false;
    const r = input.getBoundingClientRect();
    if (r.width < MIN_WIDTH || r.height < MIN_HEIGHT) return false;
    const x = r.left + r.width * HALF;
    const y = r.top + r.height * HALF;
    const hit = document.elementFromPoint(x, y);
    // The picker is in the top layer and can cover the *other* field.
    // Its own occlusion is allowed only while waiting for a choice. Both
    // fields must pass this test again without the picker before writing.
    return (
      x > 0 &&
      y > 0 &&
      x < innerWidth &&
      y < innerHeight &&
      (hit === input || (current?.panel && hit === current.panel))
    );
  }

  function safeAction(form) {
    if (!(form instanceof HTMLFormElement)) return true;
    const same = (text) => URL.parse(text || location.href, document.baseURI)?.origin === ORIGIN;
    // Named form controls can shadow the action and elements properties.
    return (
      same(formAction.call(form)) &&
      Array.from(formControls.call(form)).every(
        (element) => !element.hasAttribute("formaction") || same(element.formAction),
      )
    );
  }

  function username(input) {
    return (
      USER_TYPES.has(input.type) &&
      writable(input) &&
      (input.type === "email" || tokens(input).includes("username") || USER_HINT.test(hints(input)))
    );
  }

  function classify(focus) {
    if (!visible(focus)) return null;
    const form = focus.form || focus.closest('[role="form"]') || document.body;
    if (!form || !safeAction(form)) return null;
    const controls =
      form instanceof HTMLFormElement ? formControls.call(form) : form.querySelectorAll("input");
    const fields = Array.from(controls).filter(
      (input) => input instanceof HTMLInputElement && input.form === focus.form,
    );
    if (!fields.includes(focus)) return null;
    const passwords = fields.filter((input) => input.type === "password");
    if (passwords.length > 1 || fields.some((input) => tokens(input).includes("new-password")))
      return null;
    if (!passwords.length) {
      if (!username(focus) || !tokens(focus).includes("username")) return null;
      return { form, focus, user: focus, password: null, mode: "username" };
    }
    const [password] = passwords;
    const formName = Element.prototype.getAttribute.call(form, "name") || "";
    const formId = Element.prototype.getAttribute.call(form, "id") || "";
    if (!visible(password) || password.value.length || UNSAFE_HINT.test(formId + " " + formName))
      return null;
    const possible = fields.filter((input) => input !== password && username(input) && visible(input));
    if (possible.length > 1) return null;
    const user = possible[0] || null;
    if (focus !== password && focus !== user) return null;
    return { form, focus, user, password, mode: "login" };
  }

  function dismiss() {
    interaction += 1;
    if (!current) return;
    const previous = current;
    current = null;
    clearTimeout(previous.timer);
    previous.panel?.remove();
  }

  function valid(selection) {
    if (
      current !== selection ||
      document.visibilityState !== "visible" ||
      !document.hasFocus() ||
      location.origin !== ORIGIN ||
      selection.url !== location.href ||
      document.activeElement !== selection.focus
    )
      return false;
    const latest = classify(selection.focus);
    return (
      latest &&
      latest.form === selection.form &&
      latest.user === selection.user &&
      latest.password === selection.password &&
      latest.mode === selection.mode
    );
  }

  function send(message) {
    if (!chrome.runtime?.id) return Promise.resolve({ status: "unavailable" });
    return chrome.runtime.sendMessage(message).then(
      (value) => value || { status: "unavailable" },
      () => ({ status: "unavailable" }),
    );
  }

  function element(tag, className, text) {
    const node = document.createElement(tag);
    if (className) node.className = className;
    if (text !== undefined) node.textContent = text;
    return node;
  }

  const styles = new CSSStyleSheet();
  styles.replaceSync(`
    * { box-sizing:border-box; font-family:"Segoe UI","Microsoft YaHei UI",sans-serif; }
    section { overflow:hidden; border:1px solid #dce2ef; border-radius:14px;
      background:white; color:#15213d; box-shadow:0 14px 42px #121e3924,0 3px 9px #121e390a;
      font:14px/1.45 "Segoe UI","Microsoft YaHei UI",sans-serif; text-align:left; direction:ltr; }
    header { height:49px; display:flex; gap:9px; align-items:center; padding:0 12px 0 16px;
      background:linear-gradient(105deg,#121e39,#203762); color:white; }
    .brand { font-size:16px; font-weight:700; letter-spacing:-.3px; }
    .mark { width:21px; height:23px; display:block; position:relative; flex:none; }
    .mark::before, .mark::after { content:""; inset:0; position:absolute; background:#fff;
      clip-path:polygon(7% 18%,38% 3%,38% 78%,7% 94%); }
    .mark::after { background:linear-gradient(165deg,#b9c6ff 34%,#667fff 66%);
      clip-path:polygon(38% 38%,69% 6%,100% 6%,61% 50%,98% 94%,63% 94%,38% 69%); }
    .site { overflow:hidden; text-overflow:ellipsis; white-space:nowrap; font-size:12px;
      color:#d6e1fa; margin-left:auto; unicode-bidi:isolate; }
    button { padding:0; border:none; background:none; cursor:pointer; color:inherit; }
    .close { flex:none; height:25px; width:25px; border-radius:7px; font-size:19px; color:#d6e1fa; }
    .close:hover { background:#ffffff1f; }
    main { padding:7px; max-height:248px; overflow-y:auto; overscroll-behavior:contain; }
    .row { display:flex; width:100%; gap:11px; align-items:center; text-align:left; border-radius:9px; padding:10px; }
    .row:hover,.selected { background:#eef2ff; }
    .tile { flex:none; display:grid; place-items:center; width:34px; height:34px;
      background:#e9edff; color:#3958e9; font-weight:600; border-radius:10px; font-size:15px; }
    .details { flex:1; min-width:0; }
    strong,small { display:block; white-space:nowrap; overflow:hidden; text-overflow:ellipsis; unicode-bidi:isolate; }
    strong { font-size:14px; font-weight:600; line-height:20px; }
    small { font-size:12px; color:#62708b; line-height:19px; margin-top:1px; }
    .arrow { font-size:17px; color:#3958e9; padding-right:3px; }
    p { margin:6px 9px 10px; color:#455576; font-size:13px; line-height:1.65; }
    .open { font-size:13px; display:block; padding:9px; width:100%; background:#eef2ff; color:#2744c6; font-weight:600; border-radius:8px; }
    .open:hover { background:#dae3ff; }
    footer { background:#f5f7fc; font-size:12px; color:#62708b; padding:9px 16px; border-top:1px solid #e8ecf5; }
    @media (forced-colors:active) { .selected {outline:2px solid Highlight} }
  `);

  function place(selection, box) {
    const anchor = selection.focus.getBoundingClientRect();
    const host = selection.panel;
    const important = (name, value) => host.style.setProperty(name, value, "important");
    const width = Math.min(PANEL_WIDTH, innerWidth - SAFE - SAFE);
    if (width < MIN_SPACE) return false;
    important("width", width + "px");
    const x = Math.max(SAFE, Math.min(anchor.left, innerWidth - width - SAFE));
    const above = anchor.top - GAP - SAFE;
    const below = innerHeight - anchor.bottom - GAP - SAFE;
    const top = below < host.offsetHeight && above > below;
    const available = top ? above : below;
    const chromeHeight = host.offsetHeight - box.offsetHeight;
    if (available < MIN_SPACE || available < chromeHeight + MIN_HEIGHT) return false;
    box.style.maxHeight = Math.min(box.offsetHeight, available - chromeHeight) + "px";
    const y = top ? anchor.top - host.offsetHeight - GAP : anchor.bottom + GAP;
    important("left", x + "px");
    important("top", y + "px");
    return true;
  }

  function panel(selection) {
    selection.panel?.remove();
    const host = element("div");
    host.setAttribute("popover", "manual");
    host.setAttribute("role", "dialog");
    host.setAttribute("aria-label", "Keyfold 登录助手");
    host.style.cssText =
      "all:initial!important;position:fixed!important;inset:auto!important;display:block!important;border:none!important;padding:0!important;margin:0!important;background:transparent!important;color-scheme:light!important;overflow:visible!important;pointer-events:auto!important;";
    const shadow = host.attachShadow({ mode: "closed" });
    shadow.adoptedStyleSheets = [styles];
    const root = element("section");
    const header = element("header");
    const close = element("button", "close", "×");
    close.setAttribute("aria-label", "关闭");
    close.addEventListener("click", dismiss);
    header.append(
      element("span", "mark"),
      element("span", "brand", "Keyfold"),
      element("span", "site", location.host),
      close,
    );
    const box = element("main");
    const footer = element("footer");
    root.append(header, box, footer);
    root.addEventListener("mousedown", (event) => event.preventDefault());
    shadow.append(root);
    selection.panel = host;
    selection.rows = [];
    selection.buttons = [];
    selection.index = -1;
    return { host, box, footer };
  }

  function show(selection, content, lifetime = PANEL_MS) {
    if (!valid(selection)) {
      if (current === selection) dismiss();
      return;
    }
    const { host, box, footer } = content;
    document.documentElement.append(host);
    if (!host.isConnected) {
      dismiss();
      return;
    }
    host.showPopover();
    if (!place(selection, box)) {
      dismiss();
      return;
    }
    clearTimeout(selection.timer);
    selection.timer = setTimeout(() => {
      if (current === selection) dismiss();
    }, lifetime);
  }

  function notice(selection, status) {
    if (!valid(selection)) {
      if (current === selection) dismiss();
      return;
    }
    const labels = {
      offline: "请先打开本机 Keyfold 密钥库。",
      locked: "密钥库已锁定，请在桌面端解锁。",
      unpaired: "请从浏览器工具栏打开 Keyfold，完成配对。",
      pending: "请前往桌面端核对连接码。",
      empty: "此网站还没有账号。请在密码条目中绑定上方网站。",
      expired: "本次选择已过期，请再次点击登录框。",
      mismatch: "请打开已注册版本的 Keyfold。",
      unavailable: "无法连接，请检查本机通信注册。",
      busy: "桌面端正在处理其他操作，请稍后重试。",
      failed: "无法读取此条目，请在桌面端检查。",
    };
    if (!labels[status]) {
      dismiss();
      return;
    }
    const content = panel(selection);
    content.box.append(element("p", "", labels[status]));
    if (["offline", "locked", "empty"].includes(status)) {
      const open = element("button", "open", "打开 Keyfold");
      open.addEventListener("click", (event) => {
        if (!event.isTrusted || !valid(selection)) return;
        dismiss();
        void send({ action: "open" });
      });
      content.box.append(open);
    }
    content.footer.textContent = "主密码只在桌面端输入";
    show(selection, content, status === "expired" ? FEEDBACK_MS : PANEL_MS);
  }

  function write(input, value) {
    setter.call(input, value);
    input.dispatchEvent(new Event("input", { bubbles: true, composed: true }));
    input.dispatchEvent(new Event("change", { bubbles: true }));
  }

  function fits(input, value) {
    return typeof value === "string" && (input.maxLength < 0 || input.maxLength >= value.length);
  }

  function panelVisible(selection) {
    const panel = selection.panel;
    if (
      !panel?.isConnected ||
      !panel.matches(":popover-open") ||
      !panel.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true })
    )
      return false;
    const bounds = panel.getBoundingClientRect();
    return (
      document.elementFromPoint(bounds.left + bounds.width * HALF, bounds.top + bounds.height * HALF) ===
      panel
    );
  }

  async function choose(selection, choice) {
    if (current !== selection || selection.busy) return;
    if (!valid(selection) || !panelVisible(selection)) {
      dismiss();
      return;
    }
    selection.busy = true;
    const result = await send({ action: "fill", ticket: choice.ticket });
    if (!valid(selection) || !panelVisible(selection)) {
      if (current === selection) dismiss();
      return;
    }
    if (result.status !== "filled") {
      notice(selection, result.status);
      return;
    }
    const { user, password } = selection;
    if (
      result.username !== choice.username ||
      (user && !fits(user, result.username)) ||
      (password && !fits(password, result.password))
    ) {
      dismiss();
      return;
    }
    dismiss();
    const target = classify(selection.focus);
    if (
      !target ||
      target.form !== selection.form ||
      target.user !== user ||
      target.password !== password ||
      document.activeElement !== selection.focus ||
      !document.hasFocus() ||
      location.href !== selection.url
    )
      return;
    if (user) write(user, result.username);
    // Frameworks can replace fields or change routes in the first input event.
    if (
      password &&
      document.hasFocus() &&
      location.href === selection.url &&
      document.activeElement === selection.focus &&
      visible(password) &&
      password.type === "password" &&
      (!user || (user.isConnected && user.value === result.username)) &&
      password.form === selection.focus.form &&
      safeAction(selection.form)
    ) {
      const latest = classify(selection.focus);
      if (
        !latest ||
        latest.form !== selection.form ||
        latest.user !== user ||
        latest.password !== password
      )
        return;
      write(password, result.password);
    }
  }

  function choices(selection, result) {
    if (!result.choices.length) {
      notice(selection, "empty");
      return;
    }
    const content = panel(selection);
    selection.rows = result.choices;
    for (const choice of selection.rows) {
      const row = element("button", "row");
      const initial = Array.from(choice.title.trim())[0] || "K";
      const details = element("span", "details");
      details.append(element("strong", "", choice.title), element("small", "", choice.username));
      row.append(element("span", "tile", initial.toUpperCase()), details, element("span", "arrow", "→"));
      row.addEventListener("click", (event) => {
        if (!event.isTrusted || !row.isConnected || !selection.panel.matches(":popover-open")) return;
        const bounds = row.getBoundingClientRect();
        if (
          !bounds.width ||
          !bounds.height ||
          document.elementFromPoint(event.clientX, event.clientY) !== selection.panel
        )
          return;
        void choose(selection, choice);
      });
      content.box.append(row);
      selection.buttons.push(row);
    }
    content.footer.textContent = result.more
      ? "仅显示前 32 项，收藏账号优先"
      : selection.password
        ? "选择后填充  ·  不自动提交"
        : "此步骤仅填入账号";
    show(selection, content);
  }

  async function suggest(input) {
    if (current?.focus === input && current.panel?.isConnected) return;
    dismiss();
    // A host permission covers every port and injected scripts can outlive
    // revocation. Check the exact active origin before inspecting the form.
    const request = interaction;
    const url = location.href;
    const access = await send({ action: "check" });
    if (
      request !== interaction ||
      access.status !== "enabled" ||
      document.activeElement !== input ||
      !document.hasFocus() ||
      location.href !== url ||
      document.visibilityState !== "visible"
    )
      return;
    const selection = classify(input);
    if (!selection) return;
    selection.url = location.href;
    current = selection;
    const result = await send({ action: "list", mode: selection.mode });
    if (!valid(selection)) {
      if (current === selection) dismiss();
      return;
    }
    if (result.status === "choices") choices(selection, result);
    else notice(selection, result.status);
  }

  document.addEventListener(
    "click",
    (event) => {
      if (
        event.isTrusted &&
        event.target instanceof HTMLInputElement &&
        document.activeElement === event.target
      ) {
        void suggest(event.target);
      }
    },
    true,
  );

  document.addEventListener(
    "focusin",
    (event) => {
      if (current && event.target !== current.focus && event.target !== current.panel) dismiss();
      if (event.isTrusted && event.target instanceof HTMLInputElement && performance.now() < tabUntil) {
        tabUntil = 0;
        void suggest(event.target);
      }
    },
    true,
  );

  document.addEventListener(
    "keydown",
    (event) => {
      if (!event.isTrusted) return;
      if (event.key === "Tab") tabUntil = performance.now() + KEYBOARD_FOCUS_MS;
      if (event.key === ESCAPE) {
        dismiss();
        return;
      }
      if (!current) return;
      const { rows, buttons } = current;
      if (!rows?.length || current.busy) return;
      if (event.key === "ArrowDown" || event.key === "ArrowUp") {
        event.preventDefault();
        event.stopImmediatePropagation();
        const delta = event.key === "ArrowDown" ? STEP : -STEP;
        current.index =
          current.index < 0 && delta < 0
            ? rows.length - 1
            : (current.index + delta + rows.length) % rows.length;
        buttons.forEach((button, index) => button.classList.toggle("selected", index === current.index));
        buttons[current.index].scrollIntoView({ block: "nearest", inline: "nearest" });
      } else if (
        event.key === "Enter" &&
        current.index >= 0 &&
        current.panel?.matches(":popover-open")
      ) {
        event.preventDefault();
        event.stopImmediatePropagation();
        void choose(current, rows[current.index]);
      }
    },
    true,
  );

  document.addEventListener(
    "pointerdown",
    (event) => {
      if (current && event.target !== current.focus && event.target !== current.panel) dismiss();
    },
    true,
  );
  document.addEventListener("input", dismiss, true);
  document.addEventListener("visibilitychange", dismiss, true);
  window.addEventListener("blur", dismiss);
  window.addEventListener("pagehide", dismiss);
  window.addEventListener("resize", dismiss);
  window.addEventListener("scroll", dismiss, true);
  chrome.runtime.onMessage.addListener((message) => {
    if (message.action === "disabled" && message.origin === ORIGIN) dismiss();
  });
})();
