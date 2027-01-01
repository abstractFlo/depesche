import { Activity, useState } from "react";
import type { Settings } from "../../core/bindings/Settings";
import { useUpdateSearch } from "../../core/queries";
import { CloseQuestion } from "./close-question";
import { MailPage } from "./mail-page";
import { MAIL, type Page, PageContext } from "./pages";
import { SettingsPage } from "./settings/settings-page";

export function MainWindow({ settings }: { settings: Settings }) {
  const [page, setPage] = useState<Page>(MAIL);
  useUpdateSearch();
  return (
    <PageContext value={setPage}>
      {/* hidden rather than gone, so that the open message is still there afterwards */}
      <Activity mode={page.kind === "mail" ? "visible" : "hidden"}>
        <MailPage settings={settings} />
      </Activity>
      {page.kind !== "mail" && <SettingsPage page={page} settings={settings} />}
      <CloseQuestion settings={settings} />
    </PageContext>
  );
}
