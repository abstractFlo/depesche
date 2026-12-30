import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { ContextMenuProvider } from "./components/context-menu";
import { NoticeProvider } from "./components/notices";
import { Tooltips } from "./components/tooltip";
import { tameBrowserKeys } from "./core/browser-keys";
import { AppProvider, useFrame } from "./core/context";
import { useSettings } from "./core/queries";
import { tauriClient, tauriFrame } from "./core/tauri";
import { useTheme } from "./core/theme";
import { ComposerWindow } from "./windows/composer/composer-window";
import { MainWindow } from "./windows/main/main-window";
import "./index.css";

function CurrentWindow() {
  const { role } = useFrame();
  const { data: settings } = useSettings();
  useTheme();
  if (!settings) return null;
  switch (role.kind) {
    case "main":
      return <MainWindow settings={settings} />;
    case "composer":
      return <ComposerWindow id={role.id} />;
  }
}

tameBrowserKeys();

const root = document.getElementById("root");
if (!root) throw new Error("index.html has no #root element");

createRoot(root).render(
  <StrictMode>
    <AppProvider client={tauriClient} frame={tauriFrame}>
      <NoticeProvider>
        <ContextMenuProvider>
          <CurrentWindow />
          <Tooltips />
        </ContextMenuProvider>
      </NoticeProvider>
    </AppProvider>
  </StrictMode>,
);
