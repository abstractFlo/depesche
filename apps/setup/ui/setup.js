const { invoke } = window.__TAURI__.core;
const frame = window.__TAURI__.window.getCurrentWindow();

const FOLDS = 4;
const FOLD_MS = 420;

const element = (id) => document.getElementById(id);
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const fold = (count) => (element("strip").dataset.folds = count);

/** Shows a step. What it does not name is not there. */
function show({ title, text, primary, option = false, canClose = false, note = "" }) {
  element("title").textContent = title;
  element("text").textContent = text;
  element("note").textContent = note;
  element("option").hidden = !option;
  element("secondary").hidden = !canClose;
  element("primary").hidden = !primary;
  if (!primary) return;
  element("primary").textContent = primary.label;
  element("primary").onclick = primary.run;
  element("primary").focus({ focusVisible: false });
}

const { version, installedVersion, hasDesktopIcon } = await invoke("status");
const isUpdate = installedVersion !== null;

function ready() {
  fold(FOLDS);
  const start = { option: true, note: `Version ${version}, nur für dein Benutzerkonto` };
  if (!isUpdate) return show({ ...start, title: "Depesche", text: "Alle deine Postfächer an einem Ort. Die Nachrichten bleiben auf deinem Computer.", primary: { label: "Installieren", run: install } });
  const change = installedVersion === version ? `Version ${version} ist schon da und wird erneuert.` : `Aus Version ${installedVersion} wird ${version}.`;
  show({ ...start, title: "Depesche ist schon installiert", text: `${change} Konten und Nachrichten bleiben. Ist Depesche offen, wird es geschlossen.`, primary: { label: installedVersion === version ? "Erneuern" : "Aktualisieren", run: install } });
}

async function install() {
  show({ title: isUpdate ? "Wird aktualisiert …" : "Wird installiert …", text: "Das dauert nur einen Moment." });
  element("close").disabled = true;
  const installing = invoke("install", { desktopIcon: element("desktop-icon").checked }).then(
    () => null,
    (problem) => String(problem),
  );
  fold(0);
  await sleep(FOLD_MS);
  for (let count = 1; count < FOLDS; count++) {
    fold(count);
    await sleep(FOLD_MS);
  }
  // the last fold closes only when everything is installed
  const problem = await installing;
  element("close").disabled = false;
  if (problem !== null) return show({ title: "Das hat nicht geklappt", text: `Depesche wurde nicht installiert (${problem}). Schließ die App, falls sie noch läuft, und versuch es noch einmal.`, primary: { label: "Nochmal versuchen", run: install }, canClose: true });
  fold(FOLDS);
  await sleep(FOLD_MS);
  show({ title: isUpdate ? "Alles auf dem neuesten Stand" : "Fertig", text: "Du findest Depesche im Startmenü.", primary: { label: "Depesche öffnen", run: open }, canClose: true });
}

async function open() {
  try {
    await invoke("open_app");
  } catch (problem) {
    show({ title: "Depesche startet nicht", text: `Öffne es über das Startmenü. (${problem})`, canClose: true });
  }
}

element("desktop-icon").checked = hasDesktopIcon;
element("minimize").onclick = () => frame.minimize();
element("close").onclick = () => frame.close();
element("secondary").onclick = () => frame.close();
window.addEventListener("contextmenu", (event) => event.preventDefault());
window.addEventListener("keydown", (event) => {
  if (event.ctrlKey || /^F\d/.test(event.key)) event.preventDefault();
});

ready();
await frame.show();
