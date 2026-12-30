/** What a browser does with these, such as reloading or printing the page, makes no sense in an app. */
const BROWSER_KEYS = new Set(["F3", "F5", "F7", "Ctrl+f", "Ctrl+g", "Ctrl+j", "Ctrl+p", "Ctrl+r", "Ctrl+s", "Ctrl+u"]);

/** Names a key with its modifiers, such as "Ctrl+Shift+r". A letter without Ctrl keeps its case. */
export function keyName({ key, ctrlKey, shiftKey }: KeyboardEvent): string {
  const isCharacter = key.length === 1;
  return `${ctrlKey ? "Ctrl+" : ""}${shiftKey && (ctrlKey || !isCharacter) ? "Shift+" : ""}${ctrlKey && isCharacter ? key.toLowerCase() : key}`;
}

/** Takes the keys of the browser away. Ctrl+A marks the text it is pressed in, and never the interface. */
export function tameBrowserKeys() {
  window.addEventListener("keydown", (event) => {
    if (event.altKey) return;
    const name = keyName(event);
    if (BROWSER_KEYS.has(name)) event.preventDefault();
    // inside fields and the frame of a message the browser marks the right text by itself
    if (name !== "Ctrl+a" || !(event.target instanceof Element) || event.target.closest("input, textarea, [contenteditable=true], iframe")) return;
    event.preventDefault();
    const text = event.target.closest(".selectable");
    if (text) document.getSelection()?.selectAllChildren(text);
  });
}
