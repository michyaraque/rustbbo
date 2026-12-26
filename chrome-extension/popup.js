const enabled_toggle = document.getElementById("enabled-toggle");
const renderer_select = document.getElementById("renderer-select");
const stats_toggle = document.getElementById("stats-toggle");
const status_dot = document.getElementById("status-dot");

const sync_dot = (enabled) => {
    status_dot.classList.toggle("off", !enabled);
};

const load_popup = async () => {
    const state = await chrome.runtime.sendMessage({ type: "get_state" });
    const enabled = state?.enabled !== false;
    enabled_toggle.checked = enabled;
    sync_dot(enabled);
    renderer_select.value = state?.renderer === "webgl2" ? "webgl2" : "auto";
    stats_toggle.checked = Boolean(state?.stats);
};

enabled_toggle.addEventListener("change", async () => {
    const enabled = enabled_toggle.checked;
    sync_dot(enabled);
    await chrome.runtime.sendMessage({ type: "set_enabled", enabled });
});

renderer_select.addEventListener("change", async () => {
    const renderer = renderer_select.value === "webgl2" ? "webgl2" : "auto";
    await chrome.storage.local.set({ renderer });
});

stats_toggle.addEventListener("change", async () => {
    await chrome.storage.local.set({ stats: stats_toggle.checked });
});

load_popup().catch(() => {});
