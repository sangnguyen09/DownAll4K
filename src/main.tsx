import React from "react";
import ReactDOM from "react-dom/client";
import { isTauri } from "@tauri-apps/api/core";
import "@fontsource-variable/inter";
import App from "./App";
import { ThemeProvider } from "./lib/theme";
import "./styles.css";

if (isTauri()) {
  document.addEventListener("contextmenu", (event) => event.preventDefault(), { capture: true });
  document.addEventListener("keydown", (event) => {
    const key = event.key.toLowerCase();
    if ((event.ctrlKey || event.metaKey) && (key === "s" || key === "p")) {
      event.preventDefault();
    }
  }, { capture: true });
}

ReactDOM.createRoot(document.getElementById("root")!).render(<React.StrictMode><ThemeProvider><App/></ThemeProvider></React.StrictMode>);
