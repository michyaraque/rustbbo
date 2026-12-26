const hotel_hosts = {
    "www.habbo.com": "com",
    "habbo.com": "com",
    "www.habbo.com.br": "com.br",
    "habbo.com.br": "com.br",
    "www.habbo.de": "de",
    "habbo.de": "de",
    "www.habbo.es": "es",
    "habbo.es": "es",
    "www.habbo.fr": "fr",
    "habbo.fr": "fr",
    "www.habbo.it": "it",
    "habbo.it": "it",
    "www.habbo.nl": "nl",
    "habbo.nl": "nl",
    "www.habbo.fi": "fi",
    "habbo.fi": "fi",
    "www.habbo.com.tr": "com.tr",
    "habbo.com.tr": "com.tr",
};

const initiator_domains = [
    "habbo.com",
    "habbo.com.br",
    "habbo.de",
    "habbo.es",
    "habbo.fr",
    "habbo.it",
    "habbo.nl",
    "habbo.fi",
    "habbo.com.tr",
];

const canonical_host = (raw) => {
    const lower = (raw || "").trim().toLowerCase();
    if (!Object.prototype.hasOwnProperty.call(hotel_hosts, lower)) return "www.habbo.com";
    if (lower.startsWith("www.")) return lower;
    return `www.${lower}`;
};

const host_frame_rule_id = 1;
const cdn_frame_rule_id = 2;
const host_group_pattern = "((?:www\\.)?habbo\\.(?:com|com\\.br|de|es|fr|it|nl|fi|com\\.tr))";
const host_frame_regex = `^https://${host_group_pattern}/(?:hotelv2|client)(?:[/?](.*))?$`;
const cdn_frame_regex = "^https://images\\.habbo\\.com/habbo-clients/(.*)$";

const default_state = {
    enabled: true,
    renderer: "auto",
    stats: false,
};

const tab_rule_ids = (tab_id) => {
    const base = ((tab_id & 0x0fffffff) * 3) + 10;
    return [base, base + 1, base + 2];
};

const read_state = async () => {
    const saved = await chrome.storage.local.get(default_state);
    return {
        enabled: saved.enabled !== false,
        renderer: saved.renderer === "webgl2" ? "webgl2" : "auto",
        stats: Boolean(saved.stats),
    };
};

const update_badge = async (enabled) => {
    await chrome.action.setBadgeText({ text: enabled ? "ON" : "OFF" });
    await chrome.action.setBadgeBackgroundColor({ color: enabled ? "#d97706" : "#4e5665" });
    if (typeof chrome.action.setBadgeTextColor === "function") {
        await chrome.action.setBadgeTextColor({ color: "#ffffff" });
    }
};

const sync_redirect_rules = async (enabled) => {
    const client_url = chrome.runtime.getURL("client.html");
    const add_rules = enabled
        ? [
            {
                id: host_frame_rule_id,
                priority: 1,
                action: {
                    type: "redirect",
                    redirect: {
                        regexSubstitution: `${client_url}?host=\\1&raw=\\2`,
                    },
                },
                condition: {
                    regexFilter: host_frame_regex,
                    initiatorDomains: initiator_domains,
                    resourceTypes: ["sub_frame"],
                },
            },
            {
                id: cdn_frame_rule_id,
                priority: 1,
                action: {
                    type: "redirect",
                    redirect: {
                        regexSubstitution: `${client_url}?raw=\\1`,
                    },
                },
                condition: {
                    regexFilter: cdn_frame_regex,
                    initiatorDomains: initiator_domains,
                    resourceTypes: ["sub_frame"],
                },
            },
        ]
        : [];
    await chrome.declarativeNetRequest.updateDynamicRules({
        removeRuleIds: [host_frame_rule_id, cdn_frame_rule_id],
        addRules: add_rules,
    });
    await update_badge(enabled);
};

const install_tab_rules = async (tab_id, raw_host) => {
    const host = canonical_host(raw_host);
    const origin = `https://${host}`;
    const [ws_id, api_id] = tab_rule_ids(tab_id);
    await chrome.declarativeNetRequest.updateSessionRules({
        removeRuleIds: [ws_id, api_id],
        addRules: [
            {
                id: ws_id,
                priority: 1,
                action: {
                    type: "modifyHeaders",
                    requestHeaders: [
                        {
                            header: "Origin",
                            operation: "set",
                            value: origin,
                        },
                    ],
                },
                condition: {
                    urlFilter: "||game-",
                    resourceTypes: ["websocket"],
                    tabIds: [tab_id],
                },
            },
            {
                id: api_id,
                priority: 1,
                action: {
                    type: "modifyHeaders",
                    requestHeaders: [
                        {
                            header: "Origin",
                            operation: "set",
                            value: origin,
                        },
                        {
                            header: "Referer",
                            operation: "set",
                            value: origin,
                        },
                    ],
                },
                condition: {
                    urlFilter: `||${host}/api/client/`,
                    resourceTypes: ["xmlhttprequest", "other"],
                    tabIds: [tab_id],
                },
            },
        ],
    });
    return { ok: true, host, hotel: hotel_hosts[host] };
};

const allow_official_tab = async (tab_id, raw_host) => {
    const host = canonical_host(raw_host);
    const [, , allow_id] = tab_rule_ids(tab_id);
    await chrome.declarativeNetRequest.updateSessionRules({
        removeRuleIds: [allow_id],
        addRules: [
            {
                id: allow_id,
                priority: 2,
                action: {
                    type: "allow",
                },
                condition: {
                    initiatorDomains: initiator_domains,
                    resourceTypes: ["sub_frame"],
                    tabIds: [tab_id],
                },
            },
        ],
    });
    const target = `https://${host}/hotel`;
    const tab = await chrome.tabs.get(tab_id).catch(() => null);
    if (tab && typeof tab.url === "string" && tab.url.startsWith(target)) {
        await chrome.tabs.reload(tab_id);
    } else {
        await chrome.tabs.update(tab_id, { url: target });
    }
    return { ok: true, host };
};

const drop_tab_rules = async (tab_id) => {
    if (typeof tab_id !== "number" || tab_id < 0) return;
    await chrome.declarativeNetRequest.updateSessionRules({
        removeRuleIds: tab_rule_ids(tab_id),
    });
};

const init_extension = async () => {
    const state = await read_state();
    await chrome.storage.local.set(state);
    await sync_redirect_rules(state.enabled);
};

chrome.runtime.onInstalled.addListener(() => {
    init_extension().catch(() => {});
});

chrome.runtime.onStartup.addListener(() => {
    init_extension().catch(() => {});
});

chrome.tabs.onRemoved.addListener((tab_id) => {
    drop_tab_rules(tab_id).catch(() => {});
});

chrome.runtime.onMessage.addListener((msg, sender, reply) => {
    if (!msg || typeof msg.type !== "string") return false;

    if (msg.type === "register_session_rules") {
        const tab_id = sender.tab?.id;
        if (typeof tab_id !== "number" || tab_id < 0) {
            reply({ ok: false, error: "missing_tab" });
            return false;
        }
        install_tab_rules(tab_id, msg.host)
            .then((res) => reply(res))
            .catch((err) => reply({ ok: false, error: String(err) }));
        return true;
    }

    if (msg.type === "open_official_tab") {
        const tab_id = typeof msg.tab_id === "number" ? msg.tab_id : sender.tab?.id;
        if (typeof tab_id !== "number" || tab_id < 0) {
            reply({ ok: false, error: "missing_tab" });
            return false;
        }
        allow_official_tab(tab_id, msg.host)
            .then((res) => reply(res))
            .catch((err) => reply({ ok: false, error: String(err) }));
        return true;
    }

    if (msg.type === "set_enabled") {
        const enabled = Boolean(msg.enabled);
        chrome.storage.local
            .set({ enabled })
            .then(() => sync_redirect_rules(enabled))
            .then(() => reply({ ok: true, enabled }))
            .catch((err) => reply({ ok: false, error: String(err) }));
        return true;
    }

    if (msg.type === "get_state") {
        read_state()
            .then((state) => reply(state))
            .catch(() => reply(default_state));
        return true;
    }

    return false;
});
