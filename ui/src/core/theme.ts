import { useEffect } from "react";
import { useMedia } from "./media";
import { useSettings } from "./queries";

/** Puts the chosen theme on the page and returns the one in effect. */
export function useTheme(): "light" | "dark" {
  const { data: settings } = useSettings();
  const isSystemDark = useMedia("(prefers-color-scheme: dark)");
  const chosen = settings?.theme ?? "system";
  const theme = chosen === "system" ? (isSystemDark ? "dark" : "light") : chosen;
  useEffect(() => {
    document.documentElement.dataset.theme = theme;
  }, [theme]);
  return theme;
}
