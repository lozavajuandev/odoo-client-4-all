const { invoke, transformCallback } = window.__TAURI_INTERNALS__;

const TEXT = {
    en: {
        instances: "Instances", add: "Add an instance", address: "Address", name: "Name (optional)",
        connect: "Connect", newTab: "New tab", close: "Close tab", remove: "Remove", sure: "Remove and sign out?",
        empty: "Write the address of your Odoo.", invalid: "That address is not valid.",
        insecure_http: "That address is not encrypted. Use https://, or localhost for tests.",
        has_credentials: "Remove the user and password from the address.",
    },
    es: {
        instances: "Instancias", add: "Agregar una instancia", address: "Dirección", name: "Nombre (opcional)",
        connect: "Conectar", newTab: "Nueva pestaña", close: "Cerrar pestaña", remove: "Quitar", sure: "¿Quitar y cerrar sesión?",
        empty: "Escribe la dirección de tu Odoo.", invalid: "Esa dirección no es válida.",
        insecure_http: "Esa dirección no va cifrada. Usa https://, o localhost para pruebas.",
        has_credentials: "Quita el usuario y la contraseña de la dirección.",
    },
};
const language = navigator.language.startsWith("es") ? "es" : "en";
const text = TEXT[language];
const $ = (selector) => document.querySelector(selector);

document.documentElement.lang = language;
for (const element of document.querySelectorAll("[data-text]")) {
    element.textContent = text[element.dataset.text];
}

function button(className, label, onClick) {
    const element = document.createElement("button");
    element.type = "button";
    element.className = className;
    element.textContent = label;
    element.addEventListener("click", () => onClick(element));
    return element;
}

function tabElement(tab, state) {
    const instance = state.instances.find(({ id }) => id === tab.instance);
    const title = tab.title || instance?.name || tab.url;
    const element = document.createElement("div");
    element.className = "tab";
    element.title = `${title}\n${instance?.name ?? ""}`;
    const active = tab.id === state.active && !state.home;
    element.toggleAttribute("data-active", active);
    const open = button("title", title, () => invoke("ui_activate_tab", { tab: tab.id }));
    open.role = "tab";
    open.ariaSelected = String(active);
    const close = button("close", "×", () => invoke("ui_close_tab", { tab: tab.id }));
    close.ariaLabel = `${text.close}: ${title}`;
    element.addEventListener("auxclick", (event) => event.button === 1 && close.click());
    element.append(open, close);
    return element;
}

function instanceElement(instance) {
    const element = document.createElement("li");
    const open = button("open", "", () => invoke("ui_open_tab", { instance: instance.id }));
    const name = document.createElement("strong");
    name.textContent = instance.name;
    const address = document.createElement("small");
    address.textContent = new URL(instance.address).host;
    open.append(name, address);
    // Removing deletes the session, so it takes a second click.
    const remove = button("remove", text.remove, (self) => {
        if ("sure" in self.dataset) {
            invoke("ui_remove_instance", { instance: instance.id });
        } else {
            self.dataset.sure = "";
            self.textContent = text.sure;
        }
    });
    remove.addEventListener("blur", () => {
        delete remove.dataset.sure;
        remove.textContent = text.remove;
    });
    element.append(open, remove);
    return element;
}

let drawnInstances;
function draw(state) {
    $("#tabs").replaceChildren(...state.tabs.map((tab) => tabElement(tab, state)));
    $("#home").hidden = !state.home;
    $("h1").hidden = state.instances.length === 0;
    const instances = JSON.stringify(state.instances);
    if (instances !== drawnInstances) {
        drawnInstances = instances;
        $("#instances").replaceChildren(...state.instances.map(instanceElement));
    }
}

$("#new").ariaLabel = $("#new").title = text.newTab;
$("#new").addEventListener("click", async () => {
    const { home, tabs } = await invoke("ui_state");
    invoke("ui_show_home", { visible: !(home && tabs.length) });
});

$("#add").addEventListener("submit", async (event) => {
    event.preventDefault();
    const form = event.target;
    const submit = form.querySelector(":scope > button");
    submit.disabled = true;
    $("#error").textContent = "";
    try {
        await invoke("ui_add_instance", { address: form.address.value, name: form.elements.name.value });
        form.reset();
    } catch (error) {
        $("#error").textContent = text[error] ?? error;
        form.address.focus();
    }
    submit.disabled = false;
});

await invoke("plugin:event|listen", {
    event: "state",
    target: { kind: "Any" },
    handler: transformCallback(({ payload }) => draw(payload)),
});
draw(await invoke("ui_state"));
