import React from "react";
import ReactDOM from "react-dom/client";
import SettingsWindow from "./settings/SettingsWindow";
import "./styles/tokens.css";
import "./styles/glass.css";

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <SettingsWindow />
  </React.StrictMode>,
);
