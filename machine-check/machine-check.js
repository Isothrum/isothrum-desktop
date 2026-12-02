// The machine check (src-tauri/src/machine_check.rs): what this computer has of what the labs
// need, how to get what's missing, and Continue into the editor.
const { invoke } = window.__TAURI__.core;

const summary = document.getElementById("summary");
const list = document.getElementById("items");
const again = document.getElementById("again");

function failed(e) {
  summary.className = "summary not-ready";
  summary.textContent = String(e);
}

function el(tag, className, text) {
  const e = document.createElement(tag);
  if (className) e.className = className;
  if (text !== undefined) e.textContent = text;
  return e;
}

async function copy(text, button) {
  try {
    await navigator.clipboard.writeText(text);
    button.textContent = "Copied";
  } catch {
    button.textContent = "Select it and copy";
  }
}

function row(item) {
  const state = item.ok ? "ok" : item.required ? "missing" : "optional";
  const li = el("li", `item ${state}`);
  li.append(el("span", "mark", item.ok ? "✓" : item.required ? "✗" : "–"));
  const title = el("div");
  title.append(el("span", "name", item.name));
  if (item.found) title.append(el("span", "found", item.found));
  if (!item.ok && !item.required) title.append(el("span", "tag", "optional"));
  li.append(title);
  if (!item.ok) {
    li.append(el("div", "hint", item.hint));
    const fix = el("div", "fix");
    if (item.command) {
      fix.append(el("code", "", item.command));
      const b = el("button", "link", "Copy");
      b.type = "button";
      b.onclick = () => copy(item.command, b);
      fix.append(b);
    }
    if (item.page) {
      const b = el("button", "link", "Download page");
      b.type = "button";
      b.onclick = () => invoke("machine_check_open", { need: item.need }).catch(failed);
      fix.append(b);
    }
    if (fix.childElementCount > 0) li.append(fix);
  }
  return li;
}

async function check() {
  again.disabled = true;
  summary.className = "summary";
  summary.textContent = "Checking this computer…";
  list.replaceChildren();
  try {
    const report = await invoke("machine_check");
    list.replaceChildren(...report.items.map(row));
    summary.className = `summary ${report.ready ? "ready" : "not-ready"}`;
    summary.textContent = report.ready
      ? "Ready to run labs."
      : "Some of what every lab needs is missing: labs won't start until it's there.";
  } catch (e) {
    failed(`The check failed: ${e}`);
  } finally {
    again.disabled = false;
  }
}

again.onclick = check;
document.getElementById("continue").onclick = () =>
  invoke("machine_check_done").catch(failed);
check();
