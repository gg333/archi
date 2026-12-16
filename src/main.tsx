import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { SettingsHost } from "./components/SettingsHost";

const Root = getCurrentWebview().label === "preferences" ? SettingsHost : App;

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <Root />
  </React.StrictMode>,
);
