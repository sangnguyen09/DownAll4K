import { Moon, Sun } from "lucide-react";
import { useTheme } from "../lib/theme";

export function ThemeToggle({ title }: { title: string }) {
  const { theme, toggle } = useTheme();
  return <button className="theme-toggle" type="button" onClick={toggle} title={title} aria-label={title}>
    {theme === "dark" ? <Moon /> : <Sun />}
  </button>;
}
