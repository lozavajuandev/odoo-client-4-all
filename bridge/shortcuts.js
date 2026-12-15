// Windows and Linux only: there the page gets the keyboard and no menu sees it.
// On macOS the menu does this. Runs in Odoo pages and in our own interface.
(() => {
    "use strict";
    if (window.top !== window) {
        return;
    }
    const ACTIONS = {
        "Ctrl+KeyT": "new-tab",
        "Ctrl+KeyW": "close-tab",
        "Ctrl+KeyR": "reload",
        "F5": "reload",
        "Ctrl+Tab": "next-tab",
        "Ctrl+Shift+Tab": "previous-tab",
        "Ctrl+Shift+KeyT": "reopen-tab",
        "Ctrl+Shift+KeyK": "find",
        "Ctrl+Shift+KeyS": "hide-tabs",
        "Ctrl+Shift+KeyE": "move-tabs",
        "Ctrl+Shift+PageUp": "tab-back",
        "Ctrl+Shift+PageDown": "tab-forward",
        "Ctrl+Alt+KeyL": "downloads",
    };
    const internals = window.__TAURI_INTERNALS__;
    addEventListener(
        "keydown",
        (event) => {
            // AltGr types characters, and Windows reports it as Ctrl+Alt.
            if (!event.isTrusted || event.metaKey || event.getModifierState("AltGraph")) {
                return;
            }
            const keys = [event.ctrlKey && "Ctrl", event.altKey && "Alt", event.shiftKey && "Shift", event.code];
            const action = ACTIONS[keys.filter(Boolean).join("+")];
            if (action) {
                event.preventDefault();
                event.stopImmediatePropagation();
                internals.invoke("shortcut", { action }).catch((error) => console.warn(action, error));
            }
        },
        true,
    );
})();
