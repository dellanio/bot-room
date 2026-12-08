import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import "@fontsource-variable/inter";
import "@fontsource-variable/plus-jakarta-sans";
import "@fontsource-variable/jetbrains-mono";
import "./styles.css";
import { initTheme } from "./theme";

// tema e brilho ambiente: a escolha do dono vale desde o primeiro quadro
initTheme();
document.documentElement.dataset.glow = localStorage.getItem("botroom.glow") === "off" ? "off" : "on";

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
