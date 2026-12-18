import React from "react";
import ReactDOM from "react-dom/client";
import { invoke } from "@tauri-apps/api/core";
import App from "./app/App";
import { applyTheme } from "./lib/theme/themeEngine";
import "./styles.css";

async function startApplication() {
  try {
    const settings = await invoke<{ key: string; value: string }[]>("get_settings");
    const systemPrefersDark = window.matchMedia?.("(prefers-color-scheme: dark)").matches ?? true;
    applyTheme(settings, systemPrefersDark);
  } catch {
    // Browser preview and tests use the CSS THOTH Classic defaults.
  }
  ReactDOM.createRoot(document.getElementById("root")!).render(
    <React.StrictMode>
      <App />
    </React.StrictMode>,
  );
}

void startApplication();
