// The machine check (src-tauri/src/machine_check.rs), as a short tour on first start: what
// Isothrum is, then what its labs need on this computer, a step each (containers, VMs, extras),
// each saying what it's for and how to get what's missing; then "you're ready" into the editor.
// Opened again (Help › Machine check), it starts on that last step, the summary.
const { invoke } = window.__TAURI__.core;

const STEPS = [
  {
    id: "welcome",
    kicker: "Welcome to",
    title: "isothrum",
    intro: [
      "Isothrum is a whiteboard for network labs: drop machines on the canvas, wire them with cables and LANs, and you have a lab.",
      "Then press Run, and it comes alive on this very computer: real machines, real networks, real traffic you can capture. Break things, it's a lab!",
      "A few quick steps check that this computer has what labs need, and teach you what each piece is for.",
    ],
    needs: [],
  },
  {
    id: "containers",
    kicker: "Step 1 · the must-have",
    title: "containers",
    intro: [
      "Most machines in a lab are containers: small, fast Linux boxes that start in seconds. Docker runs them, and Docker Compose starts a whole lab of them at once.",
      "Every lab needs these three, so this is the one step that really matters.",
    ],
    needs: ["docker", "docker-running", "compose"],
  },
  {
    id: "vms",
    kicker: "Step 2 · optional",
    title: "virtual machines",
    intro: [
      "Some machines need a whole computer of their own: a Windows box, a firewall appliance, a kernel to poke at. Those run as virtual machines.",
      "Vagrant builds them, and a hypervisor (VirtualBox, say) runs them. Only labs with VMs need them: skip this for now if you like.",
    ],
    needs: ["vagrant", "hypervisor"],
  },
  {
    id: "extras",
    kicker: "Step 3 · nice to have",
    title: "extras",
    intro: [
      "Right-click a cable or a LAN and capture its traffic: every packet, live, as it crosses the wire.",
      "Wireshark shows it as it happens. Without it, a capture is saved as a .pcap file to open later.",
    ],
    needs: ["wireshark"],
  },
  {
    id: "ready",
    kicker: "The summary",
    title: "you're ready",
    intro: [],
    needs: null, // every item, as a summary
  },
];

const stepEl = document.getElementById("step");
const dots = document.getElementById("dots");
const back = document.getElementById("back");
const next = document.getElementById("next");
const skip = document.getElementById("skip");

let at = 0;
let report = null; // the last check, or null while it runs
let error = null;

function el(tag, className, text) {
  const e = document.createElement(tag);
  if (className) e.className = className;
  if (text !== undefined) e.textContent = text;
  return e;
}

function button(label, className, onclick) {
  const b = el("button", `mc-button ${className}`, label);
  b.type = "button";
  b.onclick = onclick;
  return b;
}

async function copy(text, b) {
  try {
    await navigator.clipboard.writeText(text);
    b.textContent = "Copied!";
  } catch {
    b.textContent = "Select it and copy";
  }
}

function fail(e) {
  error = String(e);
  render();
}

function row(item) {
  const state = item.ok ? "ok" : item.required ? "missing" : "optional";
  const li = el("li", `mc-item mc-${state}`);
  li.append(el("span", "mc-mark", item.ok ? "✓" : item.required ? "!" : "?"));
  const title = el("div", "mc-row");
  title.append(el("span", "mc-name", item.name));
  if (item.found) title.append(el("span", "mc-found", item.found));
  if (!item.ok && !item.required) title.append(el("span", "mc-tag", "nice to have"));
  li.append(title);
  if (!item.ok) {
    li.append(el("div", "mc-hint", item.hint));
    const fix = el("div", "mc-fix");
    if (item.command) {
      fix.append(el("code", "mc-code", item.command));
      const b = button("Copy", "mc-outline mc-small", () => copy(item.command, b));
      fix.append(b);
    }
    if (item.page) {
      fix.append(button("Get it ↗", "mc-outline mc-small", () => invoke("machine_check_open", { need: item.need }).catch(fail)));
    }
    if (fix.childElementCount > 0) li.append(fix);
  }
  return li;
}

/** The step's verdict: all there, only optional ones missing, or a must-have missing. */
function verdict(items) {
  if (items.every((i) => i.ok)) return { cls: "mc-ready", text: "All there, nice!" };
  if (items.every((i) => i.ok || !i.required)) return { cls: "mc-maybe", text: "Not here yet, and that's fine: you only need it for some labs." };
  return { cls: "mc-not-ready", text: "Something's missing here: labs won't start without it. Fix it, then check again." };
}

function checks(needs) {
  const box = el("div", "mc-checks");
  if (error) {
    box.append(el("p", "mc-summary mc-not-ready", `The check failed: ${error}`));
  } else if (!report) {
    box.append(el("p", "mc-summary", "Peeking at your toolbox…"));
    return box;
  } else {
    const items = needs ? report.items.filter((i) => needs.includes(i.need)) : report.items;
    const v = needs ? verdict(items) : null;
    if (v) box.append(el("p", `mc-summary ${v.cls}`, v.text));
    const list = el("ul", "mc-items");
    list.append(...items.map(row));
    box.append(list);
  }
  box.append(button("Check again", "mc-outline mc-small mc-again", check));
  return box;
}

function readyStep() {
  const box = el("div");
  const ok = report?.ready;
  box.append(
    el(
      "p",
      `mc-summary ${!report ? "" : ok ? "mc-ready" : "mc-not-ready"}`,
      !report ? "Peeking at your toolbox…" : ok ? "This computer is ready to run labs. Have fun!" : "Almost there: a must-have is still missing (see below), and labs won't start until it's there.",
    ),
  );
  const tip = el("div", "mc-tip");
  tip.append(el("p", "mc-tip-title", "Where to start?"));
  tip.append(
    el(
      "p",
      "",
      "Open the menu › Examples › Level 1 — One container (or “Load the example lab” on the empty canvas), then press Run. Double-click the running machine for its console, and you're in.",
    ),
  );
  box.append(tip, checks(null));
  box.append(el("p", "mc-note", "You can open this again anytime from Help › Machine check."));
  return box;
}

function render() {
  const step = STEPS[at];
  document.getElementById("kicker").textContent = step.kicker;
  // The last step says "you're ready" only when it's true.
  const almost = step.id === "ready" && report && !report.ready;
  document.getElementById("title").textContent = almost ? "almost ready" : step.title;
  stepEl.replaceChildren();
  for (const p of step.intro) stepEl.append(el("p", "mc-lead", p));
  if (step.id === "ready") stepEl.append(readyStep());
  else if (step.needs.length > 0) stepEl.append(checks(step.needs));

  dots.replaceChildren(
    ...STEPS.map((s, i) => {
      const li = el("li", `mc-dot${i === at ? " mc-dot-on" : ""}${i < at ? " mc-dot-done" : ""}`);
      const b = el("button", "mc-dot-button");
      b.type = "button";
      b.onclick = () => go(i);
      b.setAttribute("aria-label", `${s.title} (step ${i + 1} of ${STEPS.length})`);
      if (i === at) b.setAttribute("aria-current", "step");
      li.append(b);
      return li;
    }),
  );
  const last = at === STEPS.length - 1;
  back.disabled = at === 0;
  skip.hidden = last;
  next.textContent = last ? "Let's draw a lab" : at === 0 ? "Let's go" : "Next";
}

function go(i) {
  at = Math.max(0, Math.min(STEPS.length - 1, i));
  render();
}

async function check() {
  report = null;
  error = null;
  render();
  try {
    const first = !check.ran;
    check.ran = true;
    report = await invoke("machine_check");
    // Opened again: straight to the summary.
    if (first && report.seen) at = STEPS.length - 1;
  } catch (e) {
    error = String(e);
  }
  render();
}

function done() {
  invoke("machine_check_done").catch(fail);
}

back.onclick = () => go(at - 1);
next.onclick = () => (at === STEPS.length - 1 ? done() : go(at + 1));
skip.onclick = done;
document.addEventListener("keydown", (e) => {
  if (e.target instanceof HTMLButtonElement && e.key === "Enter") return;
  if (e.key === "ArrowRight") go(at + 1);
  if (e.key === "ArrowLeft") go(at - 1);
});
render();
check();
