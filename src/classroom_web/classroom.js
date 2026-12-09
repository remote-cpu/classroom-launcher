"use strict";

(() => {
  const byId = id => document.getElementById(id);
  let state;
  let tab = "store";
  let appTab = "store";
  let selected = "";
  function send(type, value) {
    window.ipc?.postMessage(JSON.stringify({ type, value }));
  }
  function element(tag, text, className) {
    const node = document.createElement(tag);
    if (text !== undefined) node.textContent = text;
    if (className) node.className = className;
    return node;
  }
  function icon(app) {
    if (!app.icon) {
      const item = element("span", "▤", "icon empty-icon");
      item.setAttribute("aria-hidden", "true");
      return item;
    }
    const item = element("img", undefined, "icon");
    item.alt = "";
    item.src = "/icons/" + encodeURIComponent(app.icon) + ".png";
    return item;
  }
  function showPanel() {
    const apps = tab !== "coding";
    byId("apps").hidden = !apps;
    byId("coding").hidden = apps;
    byId("apps-title").textContent = tab === "library" ? "My Library" : "TTA Store";
    byId("apps-subtitle").textContent = tab === "library"
      ? "Open the apps you’ve added on this PC."
      : "Discover school-approved apps for Windows.";
    byId("search").placeholder = tab === "library" ? "Search My Library" : "Search the TTA Store";
    for (const button of document.querySelectorAll("nav [data-panel]")) {
      button.setAttribute("aria-current", button.dataset.panel === tab ? "page" : "false");
    }
  }
  function action(label, app, action, primary, disabled) {
    const button = element("button", label, primary ? "primary" : undefined);
    button.type = "button";
    button.dataset.appId = app.id;
    button.dataset.appAction = action;
    button.disabled = disabled;
    return button;
  }
  function renderApps() {
    const list = byId("app-list");
    const details = byId("details");
    const active = document.activeElement;
    const focusedApp = active?.dataset.app;
    const focusedId = active?.dataset.appId;
    const focusedAction = active?.dataset.appAction;
    const wasDetail = active && details.contains(active);
    const search = byId("search").value.trim().toLocaleLowerCase();
    const available = state.apps.filter(app => (tab !== "library" || (app.member && app.installed))
      && (!search || [app.name, app.description].some(text => text.toLocaleLowerCase().includes(search))));
    byId("app-count").textContent = available.length + (available.length === 1 ? " app" : " apps");
    if (!available.some(app => app.id === selected)) selected = available[0]?.id || "";
    const scroll = list.scrollTop;
    list.replaceChildren();
    details.replaceChildren(element("p", "App details", "overline"));
    for (const app of available) {
      const row = element("li", undefined, "app-row" + (app.id === selected ? " is-selected" : ""));
      const labels = element("span", undefined, "row-text");
      labels.append(element("span", app.name, "title"), element("span", app.description, "tile-status"));
      row.append(icon(app), labels);
      if (app.member && app.installed) {
        const open = action("Open", app, "open", true, !state.canApps);
        open.setAttribute("aria-label", "Open " + app.name);
        row.append(open);
        if (!wasDetail && focusedId === app.id && focusedAction === "open" && !open.disabled) {
          queueMicrotask(() => open.focus({ preventScroll: true }));
        }
      }
      const view = element("button", "Details");
      view.type = "button";
      view.dataset.app = app.id;
      view.setAttribute("aria-label", "Details for " + app.name);
      view.setAttribute("aria-controls", "details");
      view.setAttribute("aria-pressed", String(app.id === selected));
      row.append(view);
      list.append(row);
      if (focusedApp === app.id) view.focus({ preventScroll: true });
    }
    list.scrollTop = scroll;
    const app = available.find(entry => entry.id === selected);
    if (!app) {
      details.append(element("p", search ? "No apps match your search."
        : tab === "library" ? "Install or add apps from the TTA Store to start your Library."
        : "No approved apps are currently available."));
      return;
    }
    details.append(element("h2", app.name), element("p", app.description));
    if (app.installed) {
      details.append(element("p", app.version ? "Installed · " + app.version : "Installed · Version unknown", "detail-install"));
    }
    if (app.update && app.latest) {
      details.append(element("p", "Version " + app.latest + " is available", "detail-update"));
    }
    const actions = element("div", undefined, "actions");
    function detailAction(name, label, primary, disabled) {
      const button = action(label, app, name, primary, disabled);
      actions.append(button);
      if (wasDetail && focusedId === app.id && focusedAction === name && !disabled) {
        queueMicrotask(() => button.focus({ preventScroll: true }));
      }
    }
    if (app.installed) {
      detailAction(app.member ? "open" : "add", app.member ? "Open" : "Add to Library", true, !state.canApps);
      if (app.update) detailAction("update", "Update", false, !state.canApps);
    } else {
      detailAction("install", state.installing === app.id ? "Installing…" : "Install", true,
        !state.canApps || Boolean(state.installing));
      detailAction("add", "Locate installed app…", false, !state.canApps || state.installing === app.id);
    }
    details.append(actions);
    if (app.id === "opencode" && state.projects.length) {
      const coding = element("div", undefined, "detail-coding");
      const button = element("button", "Coding workspace…");
      button.type = "button";
      button.dataset.panel = "coding";
      coding.append(button, element("p", "Edit and test in a local folder. Choose when to stage a VPS preview."));
      details.append(coding);
    }
  }
  function options(node, values, value, empty) {
    const records = values.map(text => [text, text]);
    if (empty) records.unshift(["", empty]);
    if (JSON.stringify(records) !== node.dataset.options) {
      node.dataset.options = JSON.stringify(records);
      node.replaceChildren(...records.map(([id, label]) => new Option(label, id)));
    }
    node.value = value || "";
  }
  window.renderClassroom = next => {
    const changedUser = Boolean(state?.signedIn) !== next.signedIn;
    const assetsChanged = !state || changedUser || state.canApps !== next.canApps
      || state.installing !== next.installing || state.projects.length !== next.projects.length
      || JSON.stringify(state.apps) !== JSON.stringify(next.apps);
    const previousDraft = state?.codex?.restorePrompt;
    const openingChat = next.codex && !state?.codex;
    state = next;
    for (const version of document.querySelectorAll(".version")) version.textContent = "Classroom " + next.version;
    byId("sign-in").hidden = next.signedIn;
    byId("login-bar").hidden = next.signedIn;
    byId("login-status").hidden = next.signedIn;
    byId("classroom").hidden = !next.signedIn;
    byId("remember-row").hidden = next.sharedOnly;
    byId("device-tip").textContent = next.sharedOnly
      ? "Shared PC. Classroom will forget this session when you sign out."
      : "For a shared PC, leave this box unchecked.";
    byId("status").textContent = next.signedIn ? "" : next.status;
    byId("signed-status").textContent = next.signedIn ? next.status : "";
    byId("identity").textContent = next.signedIn ? (next.accountName || next.account) : "";
    byId("student-id").textContent = next.signedIn && next.studentId ? "Student ID " + next.studentId : "";
    byId("account-mode").textContent = next.signedIn ? (next.accountMode || "") : "";
    byId("folder").textContent = next.signedIn ? next.folder : "";
    byId("remember").disabled = !next.controls["sign-in"];
    for (const button of document.querySelectorAll("[data-command]")) {
      button.disabled = !next.controls[button.dataset.command];
      if (button.dataset.command === "stage") button.hidden = !next.canReviewStage;
      if (button.dataset.command === "workspace") button.hidden = !(next.hasWorkspace ?? next.controls.workspace);
    }
    const codex = next.codex;
    byId("components-progress").textContent = next.componentProgress || "";
    const steps = next.setup || [];
    const complete = steps.filter(step => step.complete).length;
    byId("setup-bar").value = complete;
    byId("setup-count").textContent = complete + " of 5 steps complete";
    document.querySelector("[data-command=install-codex]").classList.toggle("primary", !!steps.length && !steps[1]?.complete);
    document.querySelector("[data-command=codex]").classList.toggle("primary", !steps.length || !!steps[1]?.complete);
    byId("setup-next").textContent = next.setupNext ? "Next · " + next.setupNext : "";
    const checklist = byId("coding-steps");
    const signature = JSON.stringify(steps);
    if (checklist.dataset.steps !== signature) {
      checklist.dataset.steps = signature;
      checklist.replaceChildren(...steps.map(step => element("li", (step.complete ? "✓ " : "") + step.name)));
    }
    byId("codex-chat").hidden = !codex;
    const output = byId("codex-output");
    if (output.textContent !== (codex?.output || "")) {
      output.textContent = codex?.output || "";
      output.scrollTop = output.scrollHeight;
    }
    byId("codex-chat-folder").textContent = codex?.folder || "";
    byId("codex-prompt").disabled = byId("codex-send").disabled = !codex || codex.running;
    if (!codex) byId("codex-prompt").value = "";
    else if (codex.restorePrompt && codex.restorePrompt !== previousDraft) byId("codex-prompt").value = codex.restorePrompt;
    const railCoding = document.querySelector(".rail [data-panel=coding]");
    railCoding.hidden = false;

    if (!next.signedIn && changedUser) byId("remember").checked = false;
    if (changedUser) {
      tab = appTab = "store";
      selected = "";
      byId("search").value = "";
      byId("opencode-fallback").open = false;
      byId(next.signedIn ? "classroom" : "sign-in").querySelector("button")?.focus();
    }
    if (!next.signedIn) {
      byId("app-list").replaceChildren();
      byId("details").replaceChildren();
      byId("app-count").textContent = "";
      for (const id of ["project", "model"]) {
        const control = byId(id);
        control.replaceChildren();
        delete control.dataset.options;
        control.disabled = true;
      }
      return;
    }
    options(byId("project"), next.projects, next.selectedProject, "Choose a workspace");
    options(byId("model"), next.models, next.selectedModel);
    byId("project").disabled = !next.canSelectProject;
    byId("model").disabled = !next.canSelectModel;
    if (openingChat) tab = "coding";
    showPanel();
    if (openingChat) byId("codex-prompt").focus();
    if (assetsChanged && tab !== "coding") renderApps();
  };
  document.addEventListener("click", event => {
    const button = event.target.closest("button");
    if (!button || button.disabled || !event.isTrusted) return;
    const { command, panel, app, appAction, appId } = button.dataset;
    if (command) {
      send(command, command === "sign-in" ? byId("remember").checked : undefined);
    } else if (panel && state?.signedIn) {
      tab = panel === "back" ? appTab : panel;
      showPanel();
      if (tab === "store" || tab === "library") {
        if (tab !== appTab) {
          appTab = tab;
          byId("search").value = "";
          selected = "";
        }
        renderApps();
        document.querySelector('nav button[aria-current="page"]')?.focus();
      } else {
        byId("coding").querySelector(".back").focus();
      }
    } else if (app) {
      selected = app;
      renderApps();
      if (matchMedia("(max-width: 720px)").matches) byId("details").focus();
    } else if (appAction && appId) {
      send("app", { id: appId, action: appAction });
    }
  });
  byId("codex-form").addEventListener("submit", event => {
    event.preventDefault();
    if (!event.isTrusted || !state?.codex || state.codex.running) return;
    const field = byId("codex-prompt");
    const prompt = field.value.trim();
    if (!prompt || new TextEncoder().encode(JSON.stringify(prompt)).length > 900) {
      field.setCustomValidity("Use a shorter prompt, up to 900 bytes.");
      field.reportValidity();
      return;
    }
    send("coding-prompt", prompt);
    field.value = "";
  });
  byId("codex-prompt").addEventListener("input", event => event.target.setCustomValidity(""));
  byId("search").addEventListener("input", () => state?.signedIn && renderApps());
  byId("project").addEventListener("change", () => send("project", byId("project").value));
  byId("model").addEventListener("change", () => send("model", byId("model").value));
  for (const button of document.querySelectorAll("[data-command]")) button.disabled = true;
  send("ready");
})();
