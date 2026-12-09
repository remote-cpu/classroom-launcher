"use strict";

(() => {
  const byId = id => document.getElementById(id);
  let state;
  let tab = "store";
  let appTab = "store";
  let selected = "";
  function send(type, value = undefined) {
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
    const apps = tab === "store" || tab === "library";
    byId("apps").hidden = !apps;
    byId("coding").hidden = tab !== "coding";
    byId("account").hidden = tab !== "account";
    byId("apps-title").textContent = tab === "library" ? "Library" : "TTA Store";
    for (const button of document.querySelectorAll("[data-panel]")) {
      button.setAttribute("aria-current", button.dataset.panel === tab ? "page" : "false");
    }
  }
  function renderApps() {
    const list = byId("app-list");
    const details = byId("details");
    const focused = document.activeElement?.closest("button[data-app]")?.dataset.app;
    const focusedAction = document.activeElement?.closest("button[data-app-action]")?.dataset.appAction;
    const search = byId("search").value.trim().toLocaleLowerCase();
    const available = state.apps
      .filter(app => (tab !== "library" || (app.member && app.installed))
        && (!search || [app.name, app.description].some(text => text.toLocaleLowerCase().includes(search))));
    byId("app-count").textContent = available.length + (available.length === 1 ? " app" : " apps");
    if (!available.some(app => app.id === selected)) selected = available[0]?.id || "";
    const scroll = list.scrollTop;
    list.replaceChildren();
    details.replaceChildren();
    for (const app of available) {
      const row = element("li");
      const button = element("button");
      button.type = "button";
      button.dataset.app = app.id;
      button.setAttribute("aria-pressed", String(app.id === selected));
      const labels = element("span");
      labels.append(element("span", app.name, "title"),
        element("span", app.installed ? (app.version ? "Installed · " + app.version : "Installed") : "Available", "tile-status"));
      button.append(icon(app), labels);
      row.append(button);
      list.append(row);
      if (focused === app.id) button.focus({ preventScroll: true });
    }
    list.scrollTop = scroll;
    const app = available.find(entry => entry.id === selected);
    if (!app) {
      details.append(element("p", search ? "No apps match your search."
        : tab === "library" ? "Your Library is empty. Install or add apps from the TTA Store."
        : "No approved apps are currently available."));
      return;
    }
    details.append(icon(app), element("h2", app.name), element("p", app.description));
    if (app.installed) {
      const version = app.version ? "Installed version " + app.version : "Installed version unknown";
      details.append(element("p", app.update && app.latest ? version + " · Update " + app.latest + " available" : version));
    }
    const actions = element("div", undefined, "actions");
    function appAction(action, label, primary, disabled) {
      const button = element("button", label, primary ? "primary" : undefined);
      button.type = "button";
      button.dataset.appAction = action;
      button.disabled = disabled;
      actions.append(button);
      if (focusedAction === action && !disabled) queueMicrotask(() => button.focus({ preventScroll: true }));
    }
    if (app.installed) {
      appAction(app.member ? "open" : "add", app.member ? "Open" : "Add to Library", true, !state.canApps);
      if (app.update) appAction("update", "Update", false, !state.canApps);
    } else {
      appAction("install", state.installing === app.id ? "Installing…" : "Install", true,
        !state.canApps || Boolean(state.installing));
      appAction("add", "Locate installed app…", false, !state.canApps || state.installing === app.id);
    }
    details.append(actions);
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
      || state.installing !== next.installing || JSON.stringify(state.apps) !== JSON.stringify(next.apps);
    state = next;
    byId("version").textContent = "Version " + next.version;
    byId("sign-in").hidden = next.signedIn;
    byId("classroom").hidden = !next.signedIn;
    byId("remember-row").hidden = next.sharedOnly;
    byId("device-tip").textContent = next.sharedOnly
      ? "Shared PC. Classroom will forget this session when you sign out."
      : "For a shared PC, leave this box unchecked.";
    byId("status").textContent = next.status;
    byId("identity").textContent = next.signedIn ? next.account : "";
    byId("folder").textContent = next.signedIn ? next.folder : "";
    byId("remember").disabled = !next.controls["sign-in"];
    for (const button of document.querySelectorAll("[data-command]")) {
      button.disabled = !next.controls[button.dataset.command];
    }
    if (!next.signedIn && changedUser) byId("remember").checked = false;
    if (changedUser) {
      tab = appTab = "store";
      selected = "";
      byId("search").value = "";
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
    showPanel();
    if (assetsChanged) renderApps();
  };
  document.addEventListener("click", event => {
    const button = event.target.closest("button");
    if (!button || button.disabled || !event.isTrusted) return;
    const { command, panel, app, appAction } = button.dataset;
    if (command) {
      send(command, command === "sign-in" ? byId("remember").checked : undefined);
    } else if (panel && state?.signedIn) {
      tab = panel;
      showPanel();
      if (tab === "store" || tab === "library") {
        if (tab !== appTab) {
          appTab = tab;
          byId("search").value = "";
          selected = "";
        }
        renderApps();
      }
    } else if (app) {
      selected = app;
      renderApps();
    } else if (appAction && selected) {
      send("app", { id: selected, action: appAction });
    }
  });
  byId("search").addEventListener("input", () => state?.signedIn && renderApps());
  byId("project").addEventListener("change", () => send("project", byId("project").value));
  byId("model").addEventListener("change", () => send("model", byId("model").value));
  for (const button of document.querySelectorAll("[data-command]")) button.disabled = true;
  send("ready");
})();
