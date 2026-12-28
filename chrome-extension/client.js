import { saved_folder, folder_access } from "./plugin_folder.js";

const host_to_hotel = {
    "www.habbo.com": "com",
    "www.habbo.com.br": "com.br",
    "www.habbo.de": "de",
    "www.habbo.es": "es",
    "www.habbo.fr": "fr",
    "www.habbo.it": "it",
    "www.habbo.nl": "nl",
    "www.habbo.fi": "fi",
    "www.habbo.com.tr": "com.tr",
};

const hotel_to_host = {
    com: "www.habbo.com",
    "com.br": "www.habbo.com.br",
    de: "www.habbo.de",
    es: "www.habbo.es",
    fr: "www.habbo.fr",
    it: "www.habbo.it",
    nl: "www.habbo.nl",
    fi: "www.habbo.fi",
    "com.tr": "www.habbo.com.tr",
};

const browser_keys = new Set(["F5", "F12"]);
const browser_shortcuts = new Set(["l", "n", "r", "t", "v", "w"]);

const canvas = document.getElementById("screen");
const startup_el = document.getElementById("rustbbo-startup");
const fill_el = startup_el?.querySelector(".startup-progress-fill");
const number_el = startup_el?.querySelector(".startup-number");

let set_wasm_stats = null;

chrome.storage.onChanged.addListener((changes, area) => {
    if (area !== "local" || !changes.stats) return;
    const show = Boolean(changes.stats.newValue);
    document.body.dataset.stats = show ? "1" : "0";
    if (set_wasm_stats) {
        set_wasm_stats(show);
    }
});

const is_browser_key = (ev) =>
    browser_keys.has(ev.key) ||
    ((ev.ctrlKey || ev.metaKey) && (ev.shiftKey || browser_shortcuts.has(ev.key.toLowerCase())));

canvas.addEventListener("keydown", (ev) => {
    if (!is_browser_key(ev)) ev.preventDefault();
});
canvas.addEventListener("contextmenu", (ev) => ev.preventDefault());
canvas.addEventListener("mousedown", (ev) => {
    if (ev.button === 1) ev.preventDefault();
});
canvas.addEventListener("wheel", (ev) => ev.preventDefault(), { passive: false });
canvas.addEventListener("pointerdown", () => canvas.focus({ preventScroll: true }));

window.addEventListener("focus", () => {
    if (document.body.dataset.state === "running") {
        canvas.focus({ preventScroll: true });
    }
});

const extract_ticket_from_str = (raw) => {
    if (typeof raw !== "string" || !raw) return "";
    let decoded = raw;
    try {
        decoded = decodeURIComponent(raw);
    } catch {
    }
    const v2 = decoded.match(/(hh[a-z]{2}-[a-z0-9-]+\/[a-z0-9-]{16,120}\.v\d+)/i);
    if (v2) return v2[1];
    const v4 = decoded.match(/(hh[a-z]{2}\.[a-z0-9-]{16,120}\.v\d+)/i);
    if (v4) return v4[1];
    const bare = decoded.match(/([a-z0-9-]{16,120}\.v\d+)/i);
    if (bare) return bare[1];
    return "";
};

const host_from_referrer = () => {
    if (!document.referrer) return "";
    try {
        const parsed = new URL(document.referrer);
        const h = parsed.hostname.toLowerCase();
        return h.startsWith("www.") ? h : `www.${h}`;
    } catch {
        return "";
    }
};

const code_to_host = {
    us: "www.habbo.com",
    br: "www.habbo.com.br",
    de: "www.habbo.de",
    es: "www.habbo.es",
    fr: "www.habbo.fr",
    it: "www.habbo.it",
    nl: "www.habbo.nl",
    fi: "www.habbo.fi",
    tr: "www.habbo.com.tr",
};

const host_from_ticket = (ticket) => {
    const m = (ticket || "").match(/^hh([a-z]{2})[-.]/i);
    if (!m) return "";
    return code_to_host[m[1].toLowerCase()] || "";
};

const parse_launch = () => {
    const params = new URLSearchParams(window.location.search);
    const raw_host = (params.get("host") || "").trim().toLowerCase();
    const norm_host = raw_host && !raw_host.startsWith("www.") ? `www.${raw_host}` : raw_host;
    const ref_host = host_from_referrer();
    const raw_hotel = (params.get("hotel") || "").trim().toLowerCase();
    const raw_ticket = params.get("ticket") || params.get("raw") || "";
    const ticket = extract_ticket_from_str(raw_ticket) || extract_ticket_from_str(window.location.search);
    const ticket_host = host_from_ticket(ticket);

    let host = "www.habbo.com";
    if (Object.prototype.hasOwnProperty.call(host_to_hotel, norm_host)) {
        host = norm_host;
    } else if (Object.prototype.hasOwnProperty.call(host_to_hotel, ref_host)) {
        host = ref_host;
    } else if (ticket_host) {
        host = ticket_host;
    } else if (Object.prototype.hasOwnProperty.call(hotel_to_host, raw_hotel)) {
        host = hotel_to_host[raw_hotel];
    }
    const hotel = host_to_hotel[host];

    return { host, hotel, ticket };
};

const launch = parse_launch();

const folder_check_ms = 3000;
const folder_notice = document.getElementById("folder-notice");
const folder_notice_text = document.getElementById("folder-notice-text");
const folder_notice_allow = document.getElementById("folder-notice-allow");
const folder_notice_reload = document.getElementById("folder-notice-reload");

folder_notice_allow.addEventListener("click", () => chrome.tabs.create({ url: chrome.runtime.getURL("plugins.html") }));
document.getElementById("folder-notice-close").addEventListener("click", () => {
    folder_notice.hidden = true;
});

for (const btn of document.querySelectorAll('[data-action="reload"]')) {
    btn.addEventListener("click", () => window.location.reload());
}

for (const btn of document.querySelectorAll('[data-action="official"]')) {
    btn.addEventListener("click", () => {
        chrome.runtime.sendMessage({ type: "open_official_tab", host: launch.host }).catch(() => {
            const target = `https://${launch.host}/hotel`;
            try {
                window.top.location.href = target;
            } catch {
                window.location.href = target;
            }
        });
    });
}

const send_parent = (call, target) => {
    if (window.parent === window) return;
    try {
        window.parent.postMessage(target === undefined ? { call } : { call, target }, `https://${launch.host}`);
    } catch {
    }
};

const start_heartbeat = () => {
    if (window.parent === window) return () => {};
    send_parent("heartbeat");
    const timer = window.setInterval(() => {
        if (document.body.dataset.state === "running" || document.body.dataset.state === "starting") {
            send_parent("heartbeat");
        }
    }, 25000);
    return () => window.clearInterval(timer);
};

const stop_heartbeat = start_heartbeat();

const start_preboot_progress = () => {
    let shown = 0;
    let stopped = false;
    let raf_id = 0;
    let last_time = performance.now();

    const apply = (val) => {
        const clamped = Math.max(0, Math.min(0.9, val));
        const pct = Math.round(clamped * 100);
        const px = Math.round(392 * (pct / 100));
        if (fill_el) fill_el.style.width = `${px}px`;
        if (number_el) number_el.textContent = `${pct}%`;
    };

    const tick = (now) => {
        if (stopped || document.body.dataset.state !== "starting") {
            stop();
            return;
        }
        const dt = Math.min(0.05, Math.max(0, (now - last_time) / 1000));
        last_time = now;
        shown = Math.min(0.9, shown + dt * 0.25);
        apply(shown);
        raf_id = window.requestAnimationFrame(tick);
    };

    const stop = () => {
        if (stopped) return;
        stopped = true;
        if (raf_id) {
            window.cancelAnimationFrame(raf_id);
            raf_id = 0;
        }
    };

    apply(0.02);
    raf_id = window.requestAnimationFrame(tick);
    return { stop };
};

const preboot = start_preboot_progress();

const fail_state = (state, detail = "") => {
    preboot.stop();
    stop_heartbeat();
    delete document.body.dataset.ticket;
    if (detail) {
        const el = document.getElementById(`err-${state}`);
        if (el) el.textContent = detail;
    }
    document.body.dataset.state = state;
    if (state === "not-connected" || state === "crashed") {
        send_parent("disconnect");
    }
};

window.addEventListener("error", (ev) => {
    if (ev.error instanceof WebAssembly.RuntimeError) fail_state("crashed");
});

window.addEventListener("unhandledrejection", (ev) => {
    if (ev.reason instanceof WebAssembly.RuntimeError) fail_state("crashed");
});

const read_prefs = async () => {
    const saved = await chrome.storage.local.get({ renderer: "auto", stats: false });
    return {
        renderer: saved.renderer === "webgl2" ? "webgl2" : "auto",
        stats: Boolean(saved.stats),
    };
};

const disable_webgpu = () => {
    try {
        Object.defineProperty(navigator, "gpu", {
            value: undefined,
            configurable: true,
        });
    } catch {
    }
};

const folder_notices = {
    waiting: (name) => `Chrome needs your permission to open your plugins folder "${name}". The plugins you see now are the ones kept in the browser.`,
    lost: (name) => `Chrome closed your plugins folder "${name}". Changes to plugins are not saved until you allow access again.`,
    ready: (name) => `Your plugins folder "${name}" is open again. Reload to use it.`,
};

const show_folder_notice = (state, name) => {
    folder_notice.hidden = !state;
    if (!state) return;
    folder_notice_text.textContent = folder_notices[state](name);
    folder_notice_allow.hidden = state === "ready";
    folder_notice_reload.hidden = state !== "ready";
};

const watch_plugin_folder = (folder, is_used) => {
    let shown = "";
    const look = async () => {
        const is_open = (await folder_access(folder)) === "granted";
        const state = is_used ? (is_open ? "" : "lost") : is_open ? "ready" : "waiting";
        if (state === shown) return;
        shown = state;
        show_folder_notice(state, folder.name);
    };
    const keep_looking = () => look().catch((err) => console.warn("the plugins folder is not watched", err));
    keep_looking();
    window.setInterval(keep_looking, folder_check_ms);
};

const find_plugin_folder = async () => {
    try {
        const folder = await saved_folder();
        return folder ? { folder, is_open: (await folder_access(folder)) === "granted" } : null;
    } catch (err) {
        console.warn("the plugins folder is not used", err);
        return null;
    }
};

const register_rules = async (host) => {
    const res = await chrome.runtime.sendMessage({
        type: "register_session_rules",
        host,
    });
    if (!res || !res.ok) {
        throw new Error(res?.error || "failed to register session rules");
    }
};

const parse_ticket_payload = (payload, host) => {
    if (!payload || typeof payload !== "object") return "";
    if (typeof payload.clienturl === "string" && payload.clienturl) {
        try {
            const parsed = new URL(payload.clienturl, `https://${host}`);
            const found = parsed.searchParams.get("ticket") || parsed.searchParams.get("token");
            if (found && found.trim()) {
                return extract_ticket_from_str(found.trim()) || found.trim();
            }
            const from_path = extract_ticket_from_str(parsed.pathname);
            if (from_path) return from_path;
        } catch {
        }
        const from_raw = extract_ticket_from_str(payload.clienturl);
        if (from_raw) return from_raw;
    }
    if (typeof payload.ticket === "string" && payload.ticket.trim()) return payload.ticket.trim();
    if (typeof payload.token === "string" && payload.token.trim()) return payload.token.trim();
    return "";
};

const fetch_ticket = async (host) => {
    const endpoint = `https://${host}/api/client/clientv2url`;
    const request_once = async (method) => {
        const ctrl = new AbortController();
        const timer = window.setTimeout(() => ctrl.abort(), 8000);
        try {
            const headers = { Accept: "application/json" };
            if (method === "POST") {
                headers["Content-Type"] = "application/json";
            }
            return await fetch(endpoint, {
                method,
                credentials: "include",
                cache: "no-store",
                headers,
                signal: ctrl.signal,
            });
        } finally {
            window.clearTimeout(timer);
        }
    };

    let res = await request_once("POST");
    if (res.status === 405 || res.status === 400 || res.status === 415) {
        res = await request_once("GET");
    }
    if (res.status === 401 || res.status === 403) {
        return { needs_login: true, ticket: "" };
    }
    if (res.redirected && !res.url.includes("/api/client/")) {
        return { needs_login: true, ticket: "" };
    }
    if (!res.ok) {
        return { needs_login: false, ticket: "", detail: `clientv2url HTTP ${res.status}` };
    }
    const content_type = res.headers.get("content-type") || "";
    if (!content_type.includes("json")) {
        return { needs_login: true, ticket: "" };
    }
    const payload = await res.json();
    const ticket = parse_ticket_payload(payload, host);
    if (!ticket) {
        return {
            needs_login: false,
            ticket: "",
            detail: `unexpected clientv2url payload: ${JSON.stringify(payload).slice(0, 140)}`,
        };
    }
    return { needs_login: false, ticket };
};

const compile_wasm = async (url) => {
    const res = await fetch(url);
    if (!res.ok) throw new Error(`wasm http ${res.status}`);
    if (typeof WebAssembly.compileStreaming === "function") {
        const copy = res.clone();
        try {
            return await WebAssembly.compileStreaming(res);
        } catch {
            return await WebAssembly.compile(await copy.arrayBuffer());
        }
    }
    return await WebAssembly.compile(await res.arrayBuffer());
};

const boot = async () => {
    const prefs = await read_prefs();
    if (prefs.renderer === "webgl2") {
        disable_webgpu();
    }

    await register_rules(launch.host);

    const next_query = new URLSearchParams();
    next_query.set("hotel", launch.hotel);
    window.history.replaceState(null, "", `${window.location.pathname}?${next_query.toString()}`);

    const wasm_url = chrome.runtime.getURL("wasm/web_bg.wasm");
    const ticket_job = launch.ticket
        ? Promise.resolve({ needs_login: false, ticket: launch.ticket })
        : fetch_ticket(launch.host);

    const [ticket_res, wasm_js, wasm_mod] = await Promise.all([
        ticket_job,
        import("./wasm/web.js"),
        compile_wasm(wasm_url),
    ]);

    if (ticket_res.needs_login) {
        preboot.stop();
        stop_heartbeat();
        const login_url = `https://${launch.host}/`;
        try {
            window.top.location.replace(login_url);
        } catch {
            window.location.replace(login_url);
        }
        return;
    }

    if (!ticket_res.ticket) {
        fail_state("not-connected", ticket_res.detail || "");
        return;
    }

    document.body.dataset.ticket = ticket_res.ticket;
    document.body.dataset.stats = prefs.stats ? "1" : "0";
    if (window.parent !== window) {
        document.body.dataset.statsTop = "54";
    }
    preboot.stop();
    const plugins = await find_plugin_folder();
    await wasm_js.default({ module_or_path: wasm_mod });
    if (plugins?.is_open) wasm_js.use_plugin_folder(plugins.folder);
    if (plugins) watch_plugin_folder(plugins.folder, plugins.is_open);
    if (typeof wasm_js.set_stats === "function") {
        set_wasm_stats = wasm_js.set_stats;
    }
    delete document.body.dataset.ticket;
    if (document.body.dataset.state === "starting") {
        document.body.dataset.state = "running";
    }
    send_parent("heartbeat");
    canvas.focus({ preventScroll: true });
};

boot().catch((err) => {
    console.error(err);
    fail_state("crashed");
});
