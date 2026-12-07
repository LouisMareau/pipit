import { registerSW } from "virtual:pwa-register";
import { exposeForDevConsole, isDesktop } from "./platform/desktop";
import { loadSettings } from "./platform/storage";
import { App } from "./ui/app";
import "./ui/styles.css";

// The desktop app ships its own copy of the files; only the website needs a
// service worker for offline use and updates.
if (!isDesktop()) registerSW({ immediate: true });

// A throwaway hook to try the launch bridge from the dev console.
if (import.meta.env.DEV) exposeForDevConsole();

const root = document.getElementById("app");
if (!root) throw new Error("missing #app");

loadSettings().then((settings) => new App(root, settings).start());
