import React from "react";
import ReactDOM from "react-dom/client";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import App from "./App";
import Popover from "./pages/Popover";
import "./styles.css";

const qc = new QueryClient({
  defaultOptions: { queries: { staleTime: 1500, refetchOnWindowFocus: false } },
});

// Tauri creates a separate window for the menu-bar popover and points it
// at `index.html?view=popover`. We branch on that URL param so the popover
// renders a compact summary instead of the full Dashboard.
const params = new URLSearchParams(window.location.search);
const view = params.get("view");

const Root = view === "popover" ? <Popover /> : <App />;

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <QueryClientProvider client={qc}>{Root}</QueryClientProvider>
  </React.StrictMode>,
);
