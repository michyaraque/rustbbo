const BROWSER_KEYS = new Set(["F5", "F12"]);
const BROWSER_SHORTCUTS = new Set(["l", "n", "r", "t", "w"]);

const canvas = document.getElementById("screen");

const belongsToBrowser = (event) =>
    BROWSER_KEYS.has(event.key) || ((event.ctrlKey || event.metaKey) && (event.shiftKey || BROWSER_SHORTCUTS.has(event.key.toLowerCase())));

canvas.addEventListener("keydown", (event) => {
    if (!belongsToBrowser(event)) event.preventDefault();
});
canvas.addEventListener("contextmenu", (event) => event.preventDefault());
canvas.addEventListener("wheel", (event) => event.preventDefault(), { passive: false });
canvas.addEventListener("pointerdown", () => canvas.focus());

const crashed = () => {
    document.body.dataset.state = "crashed";
};
window.addEventListener("error", (event) => {
    if (event.error instanceof WebAssembly.RuntimeError) crashed();
});
window.addEventListener("unhandledrejection", (event) => {
    if (event.reason instanceof WebAssembly.RuntimeError) crashed();
});

try {
    const build = document.body.dataset.build;
    const { default: init } = await import(`./web.js?v=${build}`);
    await init({ module_or_path: new URL(`./web_bg.wasm?v=${build}`, import.meta.url) });
    if (document.body.dataset.state === "starting") document.body.dataset.state = "running";
    canvas.focus();
} catch (error) {
    crashed();
    throw error;
}
