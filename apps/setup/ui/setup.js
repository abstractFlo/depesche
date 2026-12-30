const { invoke } = window.__TAURI__.core;
const frame = window.__TAURI__.window.getCurrentWindow();

const FOLD_MS = 420;

const element = (id) => document.getElementById(id);
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const close = () => frame.close();

/** The logo's strip of paper: all its parts are the letter, the first alone is a plain strip. */
const parts = [...element("strip").children];
const fold = (count) => parts.forEach((part, index) => part.toggleAttribute("data-open", index < count));

/** Shows a step. What it does not name is not there. */
function show({ title, text, primary, secondary, choice = "", note = "" }) {
  element("title").textContent = title;
  element("text").textContent = text;
  element("note").textContent = note;
  element("option").hidden = !choice;
  element("choice-label").textContent = choice;
  for (const [id, button] of Object.entries({ primary, secondary })) {
    element(id).hidden = !button;
    element(id).textContent = button?.label ?? "";
    element(id).onclick = button?.run;
  }
  element("primary").focus({ focusVisible: false });
}

/** Folds the strip through `counts` while the work goes on. The last fold waits until it is done; returns what went wrong. */
async function work(command, options, counts) {
  element("close").disabled = true;
  const working = invoke(command, options).then(
    () => null,
    (problem) => String(problem),
  );
  const last = counts.pop();
  for (const count of counts) {
    fold(count);
    await sleep(FOLD_MS);
  }
  const problem = await working;
  element("close").disabled = false;
  if (problem === null) {
    fold(last);
    await sleep(FOLD_MS);
  }
  return problem;
}

const { task, version, installedVersion, hasDesktopIcon } = await invoke("status");
const isUpdate = installedVersion !== null;

function askToInstall() {
  const start = { choice: "Symbol auf dem Desktop", note: `Version ${version}, nur für dein Benutzerkonto` };
  if (!isUpdate) return show({ ...start, title: "Depesche", text: "Alle deine Postfächer an einem Ort. Die Nachrichten bleiben auf deinem Computer.", primary: { label: "Installieren", run: install } });
  const change = installedVersion === version ? `Version ${version} ist schon da und wird erneuert.` : `Aus Version ${installedVersion} wird ${version}.`;
  show({ ...start, title: "Depesche ist schon installiert", text: `${change} Konten und Nachrichten bleiben. Ist Depesche offen, wird es geschlossen.`, primary: { label: installedVersion === version ? "Erneuern" : "Aktualisieren", run: install } });
}

async function install() {
  show({ title: isUpdate ? "Wird aktualisiert …" : "Wird installiert …", text: "Das dauert nur einen Moment." });
  const problem = await work("install", { desktopIcon: element("choice").checked }, [1, 2, 3, 4, 5]);
  if (problem !== null) return show({ title: "Das hat nicht geklappt", text: `Depesche wurde nicht installiert (${problem}). Schließ die App, falls sie noch läuft, und versuch es noch einmal.`, primary: { label: "Nochmal versuchen", run: install }, secondary: { label: "Schließen", run: close } });
  show({ title: isUpdate ? "Alles auf dem neuesten Stand" : "Fertig", text: "Du findest Depesche im Startmenü.", primary: { label: "Depesche öffnen", run: open }, secondary: { label: "Schließen", run: close } });
}

async function open() {
  try {
    await invoke("open_app");
  } catch (problem) {
    show({ title: "Depesche startet nicht", text: `Öffne es über das Startmenü. (${problem})`, primary: { label: "Schließen", run: close } });
  }
}

function askToRemove() {
  const text = element("choice").checked
    ? "Auch Konten, Passwörter, Nachrichten und Entwürfe werden hier gelöscht. Auf den Mailservern bleibt alles."
    : "Konten und Nachrichten bleiben auf diesem Computer, falls du Depesche später wieder installierst.";
  show({ title: "Depesche entfernen?", text, choice: "Alle meine Daten löschen", note: `Version ${installedVersion ?? version}`, primary: { label: "Entfernen", run: remove }, secondary: { label: "Behalten", run: close } });
}

async function remove() {
  const withData = element("choice").checked;
  show({ title: "Wird entfernt …", text: "Das dauert nur einen Moment." });
  const problem = await work("remove", { withData }, [4, 3, 2, 1, 0]);
  if (problem !== null) return show({ title: "Das hat nicht geklappt", text: `Depesche wurde nicht vollständig entfernt (${problem}). Schließ die App, falls sie noch läuft, und versuch es noch einmal.`, primary: { label: "Nochmal versuchen", run: remove }, secondary: { label: "Schließen", run: close } });
  show({ title: "Depesche ist entfernt", text: withData ? "Auch deine Daten sind von diesem Computer gelöscht." : "Deine Konten und Nachrichten sind noch da, falls du wiederkommst.", primary: { label: "Schließen", run: close } });
}

element("minimize").onclick = () => frame.minimize();
element("close").onclick = close;
window.addEventListener("contextmenu", (event) => event.preventDefault());
window.addEventListener("keydown", (event) => {
  if (event.ctrlKey || /^F\d/.test(event.key)) event.preventDefault();
});

fold(parts.length);
if (task === "install") {
  element("choice").checked = hasDesktopIcon;
  askToInstall();
} else {
  element("choice").onchange = () => {
    askToRemove();
    element("choice").focus();
  };
  askToRemove();
}
await frame.show();
