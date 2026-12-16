// Asked before a tab goes to sleep. True when closing the page would lose
// something: unsaved changes, a message being written, a call, a sale.
(() => {
    const shows = (selector) => document.querySelector(selector) !== null;
    const written = (field) => (field.value ?? field.textContent).trim() !== "";
    return (
        document.readyState !== "complete" ||
        location.pathname.startsWith("/pos") ||
        shows(".o_form_status_indicator_buttons:not(.invisible)") ||
        shows(".o_dialog, .modal.show, .o_selected_row, .o_list_button_save") ||
        shows("[class*='o-discuss-Call']") ||
        shows(".editor_has_snippets, .o_builder_sidebar_open") ||
        [...document.querySelectorAll(".o-mail-Composer-input")].some(written) ||
        [...document.querySelectorAll("audio, video")].some((media) => !media.paused)
    );
})()
