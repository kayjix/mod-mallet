import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { loadApi } from "./api";
import { applyTheme, initialLang, initialTheme } from "./i18n";
import { listenForWindowErrors, WindowErrorBoundary } from "./window-errors";

// Errors nothing catches go into the app's log.
listenForWindowErrors();

// Before the first paint, so the window does not flash in the other theme.
applyTheme(initialTheme());

const root = document.getElementById("root");
if (root === null) {
  throw new Error("index.html has no #root element");
}

loadApi().then((api) => {
  ReactDOM.createRoot(root).render(
    <React.StrictMode>
      <WindowErrorBoundary>
        <App api={api} startLang={initialLang()} />
      </WindowErrorBoundary>
    </React.StrictMode>,
  );
});
