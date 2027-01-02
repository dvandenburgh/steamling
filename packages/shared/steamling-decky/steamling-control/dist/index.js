const manifest = {"name":"Governor"};
const API_VERSION = 2;
const internalAPIConnection = window.__DECKY_SECRET_INTERNALS_DO_NOT_USE_OR_YOU_WILL_BE_FIRED_deckyLoaderAPIInit;
if (!internalAPIConnection) {
    throw new Error('[@decky/api]: Failed to connect to the loader as as the loader API was not initialized. This is likely a bug in Decky Loader.');
}
let api;
try {
    api = internalAPIConnection.connect(API_VERSION, manifest.name);
}
catch {
    api = internalAPIConnection.connect(1, manifest.name);
    console.warn(`[@decky/api] Requested API version ${API_VERSION} but the running loader only supports version 1. Some features may not work.`);
}
if (api._version != API_VERSION) {
    console.warn(`[@decky/api] Requested API version ${API_VERSION} but the running loader only supports version ${api._version}. Some features may not work.`);
}
const call = api.call;
const toaster = api.toaster;
const openFilePicker = api.openFilePicker;
const useQuickAccessVisible = api.useQuickAccessVisible;
const definePlugin = (fn) => {
    return (...args) => {
        return fn(...args);
    };
};

const getConfig = () => call("get_config");
const setFanMode = (mode) => call("set_fan_mode", mode);
const setLavdMode = (mode) => call("set_lavd_mode", mode);
const gameLifetime = (appid, running) => call("game_lifetime", appid, running);
/** The one game Steam says runs, or "" for none. */
const runningGame = (appid) => call("running_game", appid);
const saveTweaks = (data) => call("save_tweaks", data);
/** One game's settings, without touching what else was saved since this copy was read. */
const saveGame = (appid, game) => call("save_game", appid, game);
const exportConfig = (appid, name, basename, allowOverwrite) => call("export_config", appid, name, basename, allowOverwrite);
const configDir = () => call("config_dir");
const readConfig = (path) => call("read_config", path);
const applyConfig = (path, sourceAppid, targetAppid, targetName) => call("apply_config", path, sourceAppid, targetAppid, targetName);
const setLed = (side, r, g, b, brightness) => call("set_led", side, r, g, b, brightness);
const setLedLinked = (linked) => call("set_led_linked", linked);
const setLedEnabled = (enabled) => call("set_led_enabled", enabled);
const setLedBattery = (on) => call("set_led_battery", on);
const detectSdcard = () => call("detect_sdcard");
const formatSdcard = (label) => call("format_sdcard", label);
const setCardFolders = (on) => call("set_card_folders", on);
const shareStatus = () => call("share_status");
const setShare = (on) => call("set_share", on);
const installSamba = () => call("install_samba");
const syncStatus = () => call("sync_status");
const setSync = (on) => call("set_sync", on);
const acceptDevice = (id) => call("accept_device", id);
const deviceInfo = () => call("device_info");
const sshStatus = () => call("ssh_status");
const setSsh = (on) => call("set_ssh", on);
const usbTransferStatus = () => call("usb_transfer_status");
const setUsbTransfer = (on) => call("set_usb_transfer", on);
const restartGameMode = () => call("restart_game_mode");
const checkUpdates = () => call("check_updates");
const startUpdate = () => call("start_update");
const updateStatus = () => call("update_status");
const snapshotStatus = () => call("snapshot_status");
const startRollback = (id) => call("start_rollback", id);
const rebootSystem = () => call("reboot_system");
const calibrationStatus = () => call("calibration_status");
const calibrationStart = () => call("calibration_start");
const calibrationCancel = () => call("calibration_cancel");
const calibrationSave = () => call("calibration_save");
const calibrationReset = () => call("calibration_reset");
const panelStatus = () => call("panel_status");
const panelCalibrate = () => call("panel_calibrate");
const panelReset = () => call("panel_reset");
const cacheInfo = (appid) => call("cache_info", appid);
const clearCache = (appid) => call("clear_cache", appid);
const gyroStatus = () => call("gyro_status");
const setGyro = (enabled) => call("set_gyro", enabled);
const rumbleStatus = () => call("rumble_status");
const setRumble = (enabled, strength) => call("set_rumble", enabled, strength);
const tuningStatus = () => call("tuning_status");
const setTuning = (stick, deadzone, outer) => call("set_tuning", stick, deadzone, outer);
const paddleStatus = () => call("paddle_status");
const setPaddles = (left, right) => call("set_paddles", left, right);
const setFaceUnified = (unified) => call("set_face_unified", unified);
const overlayStatus = () => call("overlay_status");
const setOverlay = (level) => call("set_overlay", level);
const systemStats = () => call("system_stats");
const upscalerStatus = (appid) => call("upscaler_status", appid);
/** Whether the game ships something Automatic can upscale with, as its last launch found; null until
 * it has been launched. */
const suitsAutomatic = (appid) => call("suits_automatic", appid);

// One entry per language, keyed by its two-letter code ("de", "es", ...). English is the source
// text in the code, so it needs no catalog.
const catalogs = {};

function language() {
    try {
        const steam = window.LocalizationManager?.m_rgLocalesToUse?.[0];
        const raw = String(steam || navigator.language || "en").toLowerCase();
        return raw.split(/[-_]/)[0];
    }
    catch (error) {
        return "en";
    }
}
let cached;
function catalog() {
    if (cached === undefined)
        cached = catalogs[language()] || null;
    return cached;
}
function t(text, vars) {
    let out = catalog()?.[text] ?? text;
    if (vars) {
        for (const [key, value] of Object.entries(vars))
            out = out.split(`{${key}}`).join(String(value));
    }
    return out;
}

// Steam draws the quick access menu 348px wide: a 48px tab strip plus a 300px page. The menu is
// its own window, sized and placed from a placeholder in Steam's main window that is 854px wide
// and shifted right by 506px, so 348px of it is on screen. Making the placeholder wider (it is
// anchored to the right edge) brings more of the menu on screen without touching the slide-in
// transform. The friends list's expanded view resizes itself and is left alone.
const WIDTHS = { standard: 0, wide: 100, wider: 200 };
// Wide is where everyone starts: Governor's pages are laid out for it, and at Steam's own width
// their rows wrap and crowd. The key moved to .v2 so a Standard saved by an older build goes back
// to Wide once; whatever is picked after that sticks.
const KEY = "steamling-control.menu-width.v2";
const OLD_KEY = "steamling-control.menu-width";
const DEFAULT$1 = "wide";
const listeners$1 = new Set();
function getMenuWidth() {
    try {
        window.localStorage.removeItem(OLD_KEY);
        const saved = window.localStorage.getItem(KEY);
        if (saved && saved in WIDTHS)
            return saved;
    }
    catch (error) {
    }
    return DEFAULT$1;
}
function setMenuWidth(width) {
    try {
        window.localStorage.setItem(KEY, width);
    }
    catch (error) {
    }
    for (const listener of listeners$1)
        listener(width);
}
function onMenuWidth(listener) {
    listeners$1.add(listener);
    return () => listeners$1.delete(listener);
}
// Steam's hashed class names, looked up by the names its own code uses. The placeholder lives in
// Steam's main window; the panel inside it is a separate window (the menu's own document).
const viewClasses = (DFL.findClassModule((m) => m.ViewPlaceholder && m.Expanded) || DFL.quickAccessMenuClasses);
const panelClasses = (DFL.findClassModule((m) => m.TabGroupPanel && m.HeaderContainer && m.Footer) || DFL.quickAccessMenuClasses);
function cls(map, key) {
    return map?.[key] ? `.${map[key].split(" ")[0]}` : "";
}
/** For Steam's main window: the placeholder sets the size and position of the menu's window. */
function placeholderCss(width) {
    const extra = WIDTHS[width];
    const placeholder = cls(viewClasses, "ViewPlaceholder");
    if (!extra || !placeholder)
        return "";
    const expanded = cls(viewClasses, "Expanded");
    const open = expanded ? `${placeholder}:not(${expanded})` : placeholder;
    return `${open} { width: ${854 + extra}px !important; }`;
}
/** For the menu's own window: let the page, header and footer fill the extra room. */
function panelCss(width) {
    const extra = WIDTHS[width];
    if (!extra)
        return "";
    const expanded = cls(viewClasses, "Expanded");
    const notExpanded = expanded ? `:not(${expanded} *)` : "";
    const rules = [];
    const panel = cls(panelClasses, "TabGroupPanel");
    const header = cls(panelClasses, "HeaderContainer");
    const footer = cls(panelClasses, "Footer");
    if (panel)
        rules.push(`${panel}:not(.tab_Friends) { max-width: ${300 + extra}px !important; }`);
    if (header)
        rules.push(`${header}${notExpanded} { max-width: ${348 + extra}px !important; }`);
    if (footer)
        rules.push(`${footer}${notExpanded} { width: ${348 + extra}px !important; }`);
    return rules.join("\n");
}
const STYLE_ID = "steamling-control-menu-width";
/** Puts the placeholder rule into Steam's main window, or takes it out again. Returns false when
 *  that window isn't there yet, so nothing was changed. */
function applyToSteamWindow(width) {
    let doc;
    try {
        doc = DFL.findSP()?.document;
    }
    catch (error) {
    }
    if (!doc)
        return false;
    const css = width ? placeholderCss(width) : "";
    let style = doc.getElementById(STYLE_ID);
    if (!css) {
        style?.remove();
        return true;
    }
    if (!style) {
        style = doc.createElement("style");
        style.id = STYLE_ID;
        doc.head.appendChild(style);
    }
    style.textContent = css;
    return true;
}
/** At plugin load Steam's main window can still be coming up: try again for up to 15 s, so the
 *  menu opens wide the first time and not only after Governor's page has been shown. Returns a
 *  function that stops trying. */
function applyWhenReady() {
    let tries = 0;
    let timer;
    const attempt = () => {
        timer = undefined;
        if (applyToSteamWindow(getMenuWidth()) || ++tries >= 30)
            return;
        timer = setTimeout(attempt, 500);
    };
    attempt();
    return () => {
        if (timer)
            clearTimeout(timer);
    };
}

// The look Steam gives the small text under a setting, so ours reads as part of the same row.
// Set here and not in a stylesheet: modals open in Steam's main window, where the panel's isn't.
const small = { fontSize: "12px", lineHeight: "16px", color: "#b8bcbf", overflowWrap: "anywhere" };
/** The heading of a hand-built modal, matching the size Steam's own ConfirmModal titles use. */
function ModalTitle({ children }) {
    return SP_JSX.jsx("div", { style: { fontSize: "20px", fontWeight: 600, marginBottom: "8px" }, children: children });
}
/** A heading between groups of settings in a modal, where Steam has no PanelSection. */
function ModalHeading({ children }) {
    return SP_JSX.jsx("div", { style: { fontSize: "16px", fontWeight: 600, margin: "20px 0 8px" }, children: children });
}
/** A modal's buttons: one row, equal widths, wrapping when there are too many. */
function ModalButtons({ children }) {
    return (SP_JSX.jsx(DFL.Focusable, { style: { display: "grid", gridTemplateColumns: "repeat(auto-fit, minmax(150px, 1fr))", gap: "8px", marginTop: "16px" }, "flow-children": "horizontal", children: children }));
}
/** What a whole section is about, at its top. Text about one setting goes in that setting's
 * description instead; text at a tab's end is never scrolled to by the D-pad. */
function Note({ children }) {
    return SP_JSX.jsx("div", { style: { ...small, paddingBottom: "8px" }, children: children });
}
/** What went wrong, in the same words and color everywhere. Focusable, so the D-pad reaches it. */
function Problem({ children }) {
    if (!children)
        return null;
    return SP_JSX.jsx(DFL.Field, { label: SP_JSX.jsx("span", { style: { ...small, color: "#ff8080" }, children: children }), focusable: true, bottomSeparator: "none" });
}
/** A read-only line: a short value on the right, longer text below. Focusable, so the D-pad can
 * reach it: a line below a section's last control is otherwise never scrolled into view. */
function Info({ label, value, description }) {
    return (SP_JSX.jsx(DFL.Field, { label: label, description: description, padding: "compact", focusable: true, children: value === undefined ? undefined : SP_JSX.jsx("div", { style: { ...small, fontSize: "14px", lineHeight: "20px", textAlign: "right" }, children: value }) }));
}
function SelectEdit({ label, description, value, options, onChange, placeholder }) {
    const rgOptions = options.map((option) => (typeof option === "string" ? { data: option, label: option } : option));
    return (SP_JSX.jsx(DFL.PanelSectionRow, { children: label === undefined ? (SP_JSX.jsx(DFL.Dropdown, { selectedOption: value, rgOptions: rgOptions, strDefaultLabel: placeholder, onChange: (option) => onChange(option.data) })) : (SP_JSX.jsx(DFL.DropdownItem, { label: label, description: description, selectedOption: value, rgOptions: rgOptions, strDefaultLabel: placeholder, onChange: (option) => onChange(option.data) })) }));
}
/** Two actions of equal weight, side by side. */
function ButtonPair({ buttons }) {
    return (SP_JSX.jsx(DFL.PanelSectionRow, { children: SP_JSX.jsx(DFL.Focusable, { style: { display: "flex", gap: "8px", padding: "8px 0" }, "flow-children": "horizontal", children: buttons.map((button) => (SP_JSX.jsx(DFL.DialogButton, { style: { flex: 1, minWidth: 0 }, disabled: button.disabled, onClick: button.onClick, children: button.label }, button.label))) }) }));
}

/** Mounted once by Content, which stays rendered for the whole session. The panel rules render
 * here, in the menu's window; the placeholder rule goes into Steam's main window. */
function MenuWidthStyle() {
    const [width, setWidth] = SP_REACT.useState(getMenuWidth);
    SP_REACT.useEffect(() => onMenuWidth(setWidth), []);
    SP_REACT.useEffect(() => {
        applyToSteamWindow(width);
    }, [width]);
    const css = panelCss(width);
    return css ? SP_JSX.jsx("style", { children: css }) : null;
}
function MenuWidthSetting() {
    const [width, setWidth] = SP_REACT.useState(getMenuWidth);
    SP_REACT.useEffect(() => onMenuWidth(setWidth), []);
    const options = [
        { data: "standard", label: t("Standard") },
        { data: "wide", label: t("Wide") },
        { data: "wider", label: t("Wider") },
    ];
    return (SP_JSX.jsx(SelectEdit, { label: t("Menu Width"), description: t("For every page in this menu, Steam's own too."), value: width, options: options, onChange: (value) => setMenuWidth(value) }));
}

function useDebouncedSave(options) {
    const { config, field, snapshot, save, setConfig, onError, delay = 900 } = options;
    const value = config ? config[field] : undefined;
    // Latest unsaved edit; written by the debounce timer or the unmount flush below.
    const pending = SP_REACT.useRef(null);
    const flush = SP_REACT.useCallback(async () => {
        const entry = pending.current;
        if (!entry)
            return;
        pending.current = null;
        // What is on its way counts as saved: going back to the old value meanwhile is a change again.
        snapshot.current = entry.serialized;
        try {
            const next = await save(entry.value);
            snapshot.current = JSON.stringify(next[field]);
            setConfig((stored) => {
                if (!stored)
                    return stored;
                if (JSON.stringify(stored[field]) !== entry.serialized)
                    return stored;
                return { ...stored, [field]: next[field] };
            });
        }
        catch (error) {
            onError?.(error);
        }
    }, [save, field, snapshot, setConfig, onError]);
    const flushRef = SP_REACT.useRef(flush);
    flushRef.current = flush;
    SP_REACT.useEffect(() => {
        if (!config || !snapshot.current)
            return;
        const current = JSON.stringify(value);
        if (current === snapshot.current) {
            pending.current = null;
            return;
        }
        pending.current = { value, serialized: current };
        const timer = window.setTimeout(() => flushRef.current(), delay);
        return () => window.clearTimeout(timer);
    }, [value]);
    // QAM panels unmount the moment the menu closes, and the cleanup above clears the only
    // pending timer: without this flush, any edit made <delay ms before closing is dropped.
    SP_REACT.useEffect(() => () => void flushRef.current(), []);
}

// The panel is alwaysRender: it stays mounted while the menu is closed and a game runs, so
// anything that polls asks this first. Content provides it from @decky/api's
// useQuickAccessVisible; outside the panel (library modals) the default is visible.
const QamVisible = SP_REACT.createContext(true);
const useQamVisible = () => SP_REACT.useContext(QamVisible);

function Icon({ path }) {
    return (SP_JSX.jsx("svg", { style: { display: "block" }, width: "20", height: "20", viewBox: "0 0 24 24", fill: "none", stroke: "currentColor", strokeWidth: "2", strokeLinecap: "round", strokeLinejoin: "round", children: path }));
}
const tabIcons = {
    // This Game: a game cartridge, for one game's settings and tweaks.
    ThisGame: (SP_JSX.jsx(Icon, { path: SP_JSX.jsxs(SP_JSX.Fragment, { children: [SP_JSX.jsx("path", { d: "M6 3h12a1 1 0 0 1 1 1v15a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V4a1 1 0 0 1 1-1z" }), SP_JSX.jsx("rect", { width: "8", height: "6", x: "8", y: "6", rx: "1" }), SP_JSX.jsx("path", { d: "M9 17v1" }), SP_JSX.jsx("path", { d: "M12 17v1" }), SP_JSX.jsx("path", { d: "M15 17v1" })] }) })),
    // Performance: a gauge with its needle swung toward high, for the overlay, CPU scheduler, fan
    // curve and system monitor that live under this tab.
    Performance: (SP_JSX.jsx(Icon, { path: SP_JSX.jsxs(SP_JSX.Fragment, { children: [SP_JSX.jsx("path", { d: "M3.34 19a10 10 0 1 1 17.32 0" }), SP_JSX.jsx("path", { d: "M6 14h1.5" }), SP_JSX.jsx("path", { d: "M12 6.5V8" }), SP_JSX.jsx("path", { d: "M16.5 14H18" }), SP_JSX.jsx("path", { d: "m12 14 4.5-4.5" }), SP_JSX.jsx("circle", { cx: "12", cy: "14", r: "1.5", fill: "currentColor" })] }) })),
    // The gamepad: calibration, stick response, paddles and rumble all live under this tab.
    Controller: (SP_JSX.jsx(Icon, { path: SP_JSX.jsxs(SP_JSX.Fragment, { children: [SP_JSX.jsx("line", { x1: "6", x2: "10", y1: "11", y2: "11" }), SP_JSX.jsx("line", { x1: "8", x2: "8", y1: "9", y2: "13" }), SP_JSX.jsx("line", { x1: "15", x2: "15.01", y1: "12", y2: "12" }), SP_JSX.jsx("line", { x1: "18", x2: "18.01", y1: "10", y2: "10" }), SP_JSX.jsx("path", { d: "M17.32 5H6.68a4 4 0 0 0-3.978 3.59c-.006.052-.01.101-.017.152C2.604 9.416 2 14.456 2 16a3 3 0 0 0 3 3c1 0 1.5-.5 2-1l1.414-1.414A2 2 0 0 1 9.828 16h4.344a2 2 0 0 1 1.414.586L17 18c.5.5 1 1 2 1a3 3 0 0 0 3-3c0-1.545-.604-6.584-.685-7.258-.007-.05-.011-.1-.017-.151A4 4 0 0 0 17.32 5z" })] }) })),
    // NeuralScale: a small frame stretched out to a big one, with the sparkle that marks AI work: a
    // low-resolution picture scaled up by a neural network, which is what the upscaler does.
    NeuralScale: (SP_JSX.jsx(Icon, { path: SP_JSX.jsxs(SP_JSX.Fragment, { children: [SP_JSX.jsx("path", { d: "M14 3h5a2 2 0 0 1 2 2v5" }), SP_JSX.jsx("path", { d: "M21 14v5a2 2 0 0 1-2 2h-5" }), SP_JSX.jsx("rect", { width: "7", height: "7", x: "3", y: "14", rx: "1" }), SP_JSX.jsx("path", { d: "M10 14 17 7" }), SP_JSX.jsx("path", { d: "M12.5 7H17v4.5" }), SP_JSX.jsx("path", { d: "M6 2.5Q6 6.5 10 6.5Q6 6.5 6 10.5Q6 6.5 2 6.5Q6 6.5 6 2.5Z", fill: "currentColor", strokeWidth: "1" })] }) })),
    // Files: a folder, for adding games, moving files on and off the handheld, and SSH.
    Files: (SP_JSX.jsx(Icon, { path: SP_JSX.jsx("path", { d: "M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z" }) })),
    // System: a gear, for updates, the set-once screen settings and versions.
    System: (SP_JSX.jsx(Icon, { path: SP_JSX.jsxs(SP_JSX.Fragment, { children: [SP_JSX.jsx("path", { d: "M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z" }), SP_JSX.jsx("circle", { cx: "12", cy: "12", r: "3" })] }) })),
};
/** Governor's own icon: a flyball governor, the spinning regulator that holds a steam engine's speed.
 * Sized to fill the height of its row in Decky's plugin list; the view box is cropped to the
 * drawing, so none of that size goes on empty margin. */
function governorMark(size) {
    return (SP_JSX.jsxs("svg", { style: { display: "block" }, width: size, height: size, viewBox: "1.5 1 21 21", fill: "none", stroke: "currentColor", strokeWidth: "2", strokeLinecap: "round", strokeLinejoin: "round", children: [SP_JSX.jsx("line", { x1: "12", x2: "12", y1: "2", y2: "21" }), SP_JSX.jsx("path", { d: "M12 4 7.6 9.4M12 4l4.4 5.4" }), SP_JSX.jsx("circle", { cx: "6.5", cy: "11", r: "1.9", fill: "currentColor" }), SP_JSX.jsx("circle", { cx: "17.5", cy: "11", r: "1.9", fill: "currentColor" }), SP_JSX.jsx("path", { d: "M7.6 12.6 10.5 15.5M16.4 12.6 13.5 15.5" }), SP_JSX.jsx("rect", { x: "10", y: "15", width: "4", height: "2.5", rx: "0.5" }), SP_JSX.jsx("line", { x1: "7", x2: "17", y1: "21", y2: "21" })] }));
}
const pluginIcon = governorMark("1.75em");
/** Decky's own two pages, drawn for the big buttons under the plugin list (lib/deckyChrome). */
const storeIcon = (SP_JSX.jsxs("svg", { style: { display: "block" }, width: "1.75em", height: "1.75em", viewBox: "0 0 24 24", fill: "none", stroke: "currentColor", strokeWidth: "2", strokeLinecap: "round", strokeLinejoin: "round", children: [SP_JSX.jsx("path", { d: "M3 9 4.5 4h15L21 9" }), SP_JSX.jsx("path", { d: "M3 9a3 3 0 0 0 6 0 3 3 0 0 0 6 0 3 3 0 0 0 6 0" }), SP_JSX.jsx("path", { d: "M5 11.5V20h14v-8.5" }), SP_JSX.jsx("path", { d: "M10 20v-5h4v5" })] }));
const settingsIcon = (SP_JSX.jsxs("svg", { style: { display: "block" }, width: "1.75em", height: "1.75em", viewBox: "0 0 24 24", fill: "none", stroke: "currentColor", strokeWidth: "2", strokeLinecap: "round", strokeLinejoin: "round", children: [SP_JSX.jsx("circle", { cx: "12", cy: "12", r: "3" }), SP_JSX.jsx("path", { d: "M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z" })] }));

// Every Steam game and every non-Steam shortcut (emulator tiles, ROM managers, a Windows .exe on
// Proton) launches through steamling-game-launch, which applies the per-game tweaks at launch
// time, so a settings change never has to touch launch options.
// Bare name: Steam runs launch options through a shell with the system PATH (/usr/bin).
const LAUNCHER = "steamling-game-launch";
const COMMAND = "%command%";
/** The game's launch options as Steam has them; null when they can't be read. */
function getLaunchOptions(appid) {
    return new Promise((resolve) => {
        const apps = window.SteamClient?.Apps;
        if (!apps?.RegisterForAppDetails)
            return resolve(null);
        let registration;
        let timer;
        let done = false;
        const finish = (value) => {
            if (done)
                return;
            done = true;
            if (timer !== undefined)
                window.clearTimeout(timer);
            // Steam may call back before RegisterForAppDetails returns; unregister on a microtask.
            Promise.resolve().then(() => registration?.unregister?.());
            resolve(value);
        };
        timer = window.setTimeout(() => finish(null), 3000);
        try {
            registration = apps.RegisterForAppDetails(Number(appid), (details) => {
                finish(String(details?.strLaunchOptions ?? ""));
            });
        }
        catch (error) {
            finish(null);
        }
    });
}
/** null = already wrapped. Keeps the user's own options around %command%. */
function wrapLaunchOptions(current) {
    const own = current.trim();
    if (own.includes(LAUNCHER))
        return null;
    if (own.includes(COMMAND))
        return own.replace(COMMAND, `${LAUNCHER} ${COMMAND}`);
    // Without %command% Steam appends bare options as arguments, so they stay after it.
    return [`${LAUNCHER} ${COMMAND}`, own].filter(Boolean).join(" ");
}
// NeuralScale's own launch options (lib/neuralscale.ts), wherever they sit.
const NS_TOKEN = /(^|\s)NEURALSCALE\w*=("[^"]*"|\S*)/g;
/** The NEURALSCALE... settings in a game's launch options. */
function neuralScaleTokens(current) {
    return Array.from(current.matchAll(NS_TOKEN), (match) => match[0].trim());
}
/** The launch options with `tokens` in place of any NeuralScale ones. They go first, where the
 * shell takes them as settings for everything after, the launcher included; the rest stay as
 * they were. */
function withNeuralScale(current, tokens) {
    const rest = current.replace(NS_TOKEN, "").trim();
    return [...tokens, wrapLaunchOptions(rest) ?? rest].join(" ");
}
/** What to paste into a game's empty launch options. */
const neuralScaleLine = (tokens) => withNeuralScale("", tokens);
/** Bails rather than clobber when the current value can't be read. */
async function setNeuralScaleOptions(appid, tokens) {
    const apps = window.SteamClient?.Apps;
    if (!apps?.SetAppLaunchOptions)
        return false;
    const current = await getLaunchOptions(appid);
    if (current === null)
        return false;
    apps.SetAppLaunchOptions(Number(appid), withNeuralScale(current, tokens));
    return true;
}
/** Bails rather than clobber when the current value can't be read. */
async function ensureLaunchWrapper(appid) {
    const apps = window.SteamClient?.Apps;
    if (!apps?.SetAppLaunchOptions)
        return false;
    const current = await getLaunchOptions(appid);
    if (current === null)
        return false;
    const next = wrapLaunchOptions(current);
    if (next !== null)
        apps.SetAppLaunchOptions(Number(appid), next);
    return true;
}
async function wrapShortcuts(appids) {
    for (const appid of appids)
        await ensureLaunchWrapper(appid);
}
async function wrapAllGames(appids) {
    let next = 0;
    const worker = async () => {
        while (next < appids.length)
            await ensureLaunchWrapper(appids[next++]);
    };
    await Promise.all(Array.from({ length: Math.min(8, appids.length) }, worker));
}
/** New installs get wrapped once their download queues; returns the unregister. */
function registerDownloadWrapper(isGame) {
    const downloads = window.SteamClient?.Downloads;
    if (!downloads?.RegisterForDownloadItems)
        return () => { };
    const pending = new Set();
    let timer;
    const flush = () => {
        timer = undefined;
        const ids = Array.from(pending);
        pending.clear();
        wrapAllGames(ids.filter(isGame));
    };
    // Each queue item is { item_data: [{ appid, ... }] }: the appids live in item_data.
    const handle = downloads.RegisterForDownloadItems((_paused, items) => {
        if (!Array.isArray(items))
            return;
        for (const item of items) {
            for (const entry of Object.values(item?.item_data || {})) {
                const appid = String(entry?.appid ?? "");
                if (appid && appid !== "0")
                    pending.add(appid);
            }
        }
        if (timer === undefined)
            timer = window.setTimeout(flush, 1500);
    });
    return () => {
        if (timer !== undefined)
            window.clearTimeout(timer);
        try {
            handle?.unregister?.();
        }
        catch (error) {
        }
    };
}

// Steam's Vite UI keeps most of its parts private to the file they are written in, where a search
// of what files export can't see them. Decky 4 reads the inside of each file too, as findVar; Decky
// 3, on the webpack UI, has no such thing and doesn't need it.
const findVar = window.DFL?.findVar;
/** Can this Decky look inside Steam's files, not only at what they export? */
const seesPrivateParts = typeof findVar === "function";
/** A part of Steam's own code, exported or not; undefined when it isn't there. */
function findSteamPart(filter) {
    return DFL.findModuleExport(filter) ?? findVar?.(filter);
}

// Drives the same state as Steam's own per-game compatibility dropdown (SpecifyCompatTool +
// app details), so never store a shadow copy: the two UIs stay in sync by construction.

// Steam's tool list is only reachable through its react-query hook, which throws
// without Steam's QueryClient in context; a throwaway root under Steam's provider
// works from any tree (QAM panel, modals, import flow).
const steam = {
    hook: null,
    provider: null,
    client: null,
    createRoot: null,
};
function findSteam() {
    steam.hook || (steam.hook = findSteamPart((e) => typeof e === "function" && e.toString().includes("Failed to fetch available compat tools")));
    steam.provider || (steam.provider = findSteamPart((e) => {
        if (typeof e !== "function")
            return false;
        const src = e.toString();
        return src.length < 400 && /\.mount\(\)/.test(src) && /unmount\(\)/.test(src) && /children/.test(src);
    }));
    steam.client || (steam.client = findSteamPart((e) => e && typeof e === "object" && typeof e.getQueryCache === "function" && typeof e.invalidateQueries === "function"));
    steam.createRoot || (steam.createRoot = DFL.findModule((m) => typeof m?.createRoot === "function")?.createRoot);
    return !!(steam.hook && steam.provider && steam.client && steam.createRoot);
}
class ProbeBoundary extends SP_REACT.Component {
    constructor() {
        super(...arguments);
        this.state = { failed: false };
    }
    static getDerivedStateFromError() {
        return { failed: true };
    }
    componentDidCatch(error) {
        this.props.onError(error);
    }
    render() {
        return this.state.failed ? null : this.props.children;
    }
}
function steamCompatTools(appid) {
    return new Promise((resolve) => {
        let root = null;
        const finish = (tools) => {
            clearTimeout(timer);
            resolve(tools);
            setTimeout(() => root?.unmount(), 0);
        };
        const timer = setTimeout(() => finish([]), 10000);
        const Probe = () => {
            const [query] = steam.hook(Number(appid));
            if (query.status === "success")
                finish(fromSteam(query.data));
            else if (query.status === "error")
                finish([]);
            return null;
        };
        try {
            root = steam.createRoot(document.createElement("div"));
            root.render(SP_REACT.createElement(ProbeBoundary, { onError: () => finish([]) }, SP_REACT.createElement(steam.provider, { client: steam.client }, SP_REACT.createElement(Probe))));
        }
        catch {
            finish([]);
        }
    });
}
function fromSteam(data) {
    return (data?.tools ?? [])
        .filter((tool) => !tool.is_incompatible)
        .map((tool) => ({ name: String(tool.name ?? ""), label: String(tool.display_name || tool.name || "") }))
        .filter((tool) => tool.name);
}
async function availableCompatTools(appid) {
    const apps = window.SteamClient?.Apps;
    try {
        if (apps?.GetAvailableCompatTools) {
            const tools = await apps.GetAvailableCompatTools(Number(appid));
            if (!Array.isArray(tools))
                return [];
            return tools
                .map((tool) => ({
                name: String(tool?.strToolName ?? ""),
                label: String(tool?.strDisplayName ?? tool?.strToolName ?? ""),
            }))
                .filter((tool) => tool.name);
        }
        return findSteam() ? await steamCompatTools(appid) : [];
    }
    catch {
        return [];
    }
}
/** Live view of the game's current tool; fires again when it changes anywhere (incl. Steam's UI). */
function registerForCompatTool(appid, onChange) {
    const apps = window.SteamClient?.Apps;
    if (!apps?.RegisterForAppDetails)
        return () => { };
    const registration = apps.RegisterForAppDetails(Number(appid), (details) => {
        onChange(String(details?.strCompatToolName ?? ""));
    });
    return () => registration?.unregister?.();
}
function setCompatTool(appid, tool) {
    window.SteamClient?.Apps?.SpecifyCompatTool?.(Number(appid), tool);
    // A shortcut picked up after the load-time sweep still gets the launcher.
    if (tool && Number(appid) >= 0x80000000)
        ensureLaunchWrapper(appid);
}
/** Resolve an imported Proton pick against this device's tools. Unknown ARM-named tools
 *  fall back to the cachy ARM Proton; unknown x86-named ones to a Proton 11. */
function resolveCompatTool(wanted, tools) {
    if (!wanted)
        return { tool: "", fallback: false };
    if (tools.some((tool) => tool.name === wanted))
        return { tool: wanted, fallback: false };
    const haystack = (tool) => `${tool.name} ${tool.label}`;
    const isArm = /arm/i.test(wanted);
    const fallback = isArm
        ? tools.find((tool) => /cachy/i.test(haystack(tool)) && !/x86/i.test(haystack(tool)))
        : tools.find((tool) => /(^|\D)11(\D|$)/.test(haystack(tool)) && !/arm|cachy/i.test(haystack(tool)));
    return { tool: fallback?.name || "", fallback: true };
}

/** Whether Automatic upscales this game, as its last launch found: "gave-up" if the game wouldn't
 * run with it, and null if that isn't known, or `on` is false. */
function useSuitsAutomatic(appid, on) {
    const [suits, setSuits] = SP_REACT.useState(null);
    const visible = useQamVisible();
    SP_REACT.useEffect(() => {
        setSuits(null);
        if (!appid || !visible || !on)
            return;
        let live = true;
        suitsAutomatic(appid)
            .then((found) => {
            if (live)
                setSuits(found);
        })
            .catch(() => { });
        return () => {
            live = false;
        };
    }, [appid, visible, on]);
    return suits;
}

// NeuralScale's choices, shared by the NeuralScale tab, the library modal and suggestions.
// steamling-game-launch hands each one to the layer as a NEURALSCALE_* variable.
const gpuUpscalers = [
    { data: "steamling", label: t("Steamling Upscaler") },
    { data: "fsr4_1_lite_gpu", label: t("FSR 4 Lite") },
    { data: "fsr3", label: t("FSR 3") },
    { data: "sgsr2", label: t("Snapdragon GSR 2") },
];
/** What runs on the GPU when the game asks for DLSS, FSR or XeSS. For DLSS it's told it has an RTX
 * card. The NPU entry only shows once a QNN runtime has been supplied. The layer's "auto" is
 * left out: it always picks ours. */
const upscalerOptions = (npu) => [
    { data: "", label: t("Off") },
    ...gpuUpscalers,
    ...(npu ? [{ data: "fsr4_1_lite_npu", label: t("FSR 4 Lite (NPU)") }] : []),
];
/** Automatic, for every game: the upscaler a game gets by itself when it ships DLSS, FSR or XeSS
 * and has no Upscaler pick of its own. The GPU ones only, as steamling-game-launch's NS_AUTO_BACKENDS. */
const autoOptions = [{ data: "", label: t("Off") }, ...gpuUpscalers];
/** What the automatic upscaler is called. */
const autoName = (upscaler) => autoOptions.find((option) => option.data === upscaler)?.label ?? "";
/** The Upscaler list's entry for "no pick of its own": the setting is left out of the game's
 * settings, so Automatic decides. */
const AUTOMATIC = "automatic";
/** The automatic upscaler set for every game, or "" when there is none. */
const automaticUpscaler = (globalSettings) => pick(autoOptions, globalSettings.upscalerAuto);
const sharpnessOptions = [
    { data: "", label: t("Default") },
    { data: "0", label: t("Off") },
    { data: "25", label: "25%" },
    { data: "50", label: "50%" },
    { data: "75", label: "75%" },
    { data: "100", label: "100%" },
];
/** How hard the NPU may clock. Without one of these the layer finds the slowest that keeps up. */
const powerOptions = [
    { data: "", label: t("Balanced") },
    { data: "turbo", label: t("Turbo") },
    { data: "burst", label: t("Maximum") },
];
/** For a game whose colors come out wrong: its frames aren't the linear HDR FSR expects. */
const colorOptions = [
    { data: "", label: t("Off") },
    { data: "srgb", label: t("Standard (sRGB)") },
    { data: "pq", label: t("HDR (PQ)") },
];
/** The GPU memory the game is told it has; the handheld's GPU shares the system RAM. */
const vramOptions = [
    { data: "", label: t("Default") },
    { data: "4096", label: "4 GB" },
    { data: "6144", label: "6 GB" },
    { data: "8192", label: "8 GB" },
];
/** The sizes this handheld can back: the GPU shares its RAM, so only those below it, plus one
 * already saved, so the list shows what the game gets. All of them when the RAM isn't known. */
function vramOptionsFor(memoryMb, stored) {
    return vramOptions.filter((option) => !option.data || !memoryMb || Number(option.data) < memoryMb || option.data === String(stored ?? ""));
}
/** Red Dead Redemption 2 on Steam; the layer only patches a process it knows is RDR2. */
const RDR2_APPID = "1174180";
const isNpuBackend = (backend) => backend.endsWith("_npu");
/** What the layer calls each upscaler in its status file, and what it's called here. */
const STATUS_NAMES = {
    "Steamling-Upscaler": t("Steamling Upscaler"),
    "FSR4.1-Lite-GPU": t("FSR 4 Lite"),
    "FSR4.1-Lite-NPU": t("FSR 4 Lite (NPU)"),
    "FSR3.1-GPU": t("FSR 3"),
    "SGSR2-Adreno": t("Snapdragon GSR 2"),
    Blit: t("Plain stretch"),
};
function upscalerName(tag) {
    const name = tag.split(" (")[0];
    return STATUS_NAMES[name] ?? name;
}
/** Why it isn't the upscaler that was picked, or "" if it is. */
function standInNote(tag, reason) {
    if (!tag.includes("fallback") || reason === "setting_up")
        return "";
    return reason.endsWith("res_unsupported")
        ? t("The one you picked doesn't work at this game's size, so this one stands in.")
        : t("The one you picked doesn't work in this game, so this one stands in ({reason}).", { reason });
}
/** Why the GPU does the NPU's part, from the layer's status file. "" when it doesn't have to. */
function npuNote(reason) {
    if (reason === "npu_starting")
        return t("The NPU is getting ready, which takes longer the first time. Until then the GPU does its part.");
    if (reason.startsWith("npu_"))
        return t("The NPU doesn't work in this game, so the GPU does its part ({reason}).", { reason });
    return "";
}
/** One of `options`' values, or "" when the stored one isn't (any more). */
function pick(options, stored) {
    const value = String(stored ?? "");
    return options.some((option) => option.data === value) ? value : "";
}
/** The settings as Steam launch options, read by steamling-game-launch. Off still says so, to
 * turn off an upscaler Governor has on for the game. */
function launchTokens(values) {
    const backend = String(values.upscaler ?? "");
    if (!backend)
        return ["NEURALSCALE=off"];
    const tokens = [`NEURALSCALE=${backend}`];
    const add = (name, value) => {
        if (value)
            tokens.push(`${name}=${value}`);
    };
    add("NEURALSCALE_SHARPNESS", pick(sharpnessOptions, values.upscalerSharpness));
    if (isNpuBackend(backend))
        add("NEURALSCALE_POWER", pick(powerOptions, values.upscalerPower));
    add("NEURALSCALE_COLOR", pick(colorOptions, values.upscalerColor));
    if (values.upscalerAutoExposure === true)
        tokens.push("NEURALSCALE_AUTO_EXPOSURE=1");
    if (values.upscalerNoDisplayMv === true)
        tokens.push("NEURALSCALE_NO_DISPLAY_MV=1");
    add("NEURALSCALE_VRAM_MB", pick(vramOptions, values.upscalerVramMb));
    if (values.upscalerRdr2 === true)
        tokens.push("NEURALSCALE_RDR2=1");
    if (values.upscalerLog === true)
        tokens.push("NEURALSCALE_LOG=2");
    return tokens;
}
const BUILT = ["", "_SHARPNESS", "_POWER", "_COLOR", "_AUTO_EXPOSURE", "_NO_DISPLAY_MV", "_VRAM_MB", "_RDR2", "_LOG"];
/** The ones typed in by hand that have no setting here, such as NEURALSCALE_RENDER. */
const otherTokens = (tokens) => tokens.filter((token) => !BUILT.includes(token.split("=")[0].slice("NEURALSCALE".length)));
/** The settings those launch options stand for, so a line that's already there can be edited. A
 * value the lists don't have is left out. */
function fromLaunchTokens(tokens) {
    const env = Object.fromEntries(tokens.map((token) => {
        const at = token.indexOf("=");
        return [token.slice(0, at), token.slice(at + 1).replace(/^"(.*)"$/, "$1")];
    }));
    return {
        upscaler: pick(upscalerOptions(true), env.NEURALSCALE),
        upscalerSharpness: pick(sharpnessOptions, env.NEURALSCALE_SHARPNESS),
        upscalerPower: pick(powerOptions, env.NEURALSCALE_POWER),
        upscalerColor: pick(colorOptions, env.NEURALSCALE_COLOR),
        upscalerAutoExposure: env.NEURALSCALE_AUTO_EXPOSURE === "1",
        upscalerNoDisplayMv: env.NEURALSCALE_NO_DISPLAY_MV === "1",
        upscalerVramMb: pick(vramOptions, env.NEURALSCALE_VRAM_MB),
        upscalerRdr2: env.NEURALSCALE_RDR2 === "1",
        upscalerLog: env.NEURALSCALE_LOG === "2",
    };
}

// Steam's per-game Game Resolution (Properties → General), read live and written straight back, so
// the two never disagree. The game draws at that size and gamescope fills the screen with it.
const DEFAULT = "Default";
/** Sizes worth offering for this screen: 720 lines and half the screen, in its own shape. */
function sizes(screen) {
    const [width, height] = screen?.length === 2 ? screen : [1920, 1080];
    const even = (n) => Math.round(n / 2) * 2;
    return [720, height / 2]
        .filter((lines) => lines < height)
        .map((lines) => `${even((width * lines) / height)}x${even(lines)}`);
}
function resolutionOptions(screen, current, defaultLabel) {
    const options = [DEFAULT, ...sizes(screen)];
    // one picked in Steam that isn't in our short list
    if (current && !options.includes(current))
        options.push(current);
    return options.map((data) => ({ data, label: data === DEFAULT ? defaultLabel : data }));
}
/** Live view of the game's resolution; fires again when it changes anywhere (Steam's UI too).
 * Never fires on a Steam that doesn't have the setting. */
function registerForResolution(appid, onChange) {
    const apps = window.SteamClient?.Apps;
    if (!apps?.RegisterForAppDetails || !apps?.SetAppResolutionOverride)
        return () => { };
    const registration = apps.RegisterForAppDetails(Number(appid), (details) => {
        if (typeof details?.strResolutionOverride === "string")
            onChange(details.strResolutionOverride || DEFAULT);
    });
    return () => registration?.unregister?.();
}
function setResolution(appid, resolution) {
    window.SteamClient?.Apps?.SetAppResolutionOverride?.(Number(appid), resolution);
}
/** What the resolution becomes when Lower Graphics changes to `level`, or null to leave it. It goes
 * down along with the graphics, and back up, unless a size was picked by hand or an upscaler
 * already draws the game small and needs the full size to fill. */
function resolutionFor(level, screen, current, upscaled) {
    const [small] = sizes(screen);
    if (!small || !current)
        return null;
    if (level && current === DEFAULT && !upscaled)
        return small;
    if (!level && current === small)
        return DEFAULT;
    return null;
}

// Audio buffer (PULSE_LATENCY_MSEC): absorbs FEX-mixer overruns (SFX-burst crackle) at the
// cost of audio latency — keep rhythm games on Default.
const audioLatencyOptions = [
    { data: "", label: t("Default") },
    { data: "60", label: t("60 ms") },
    { data: "90", label: t("90 ms") },
    { data: "120", label: t("120 ms") },
];
/** steamling-game-launch turns the game's graphics down below what its menu offers. */
const graphicsOptions = [
    { data: "auto", label: t("Automatic") },
    { data: "", label: t("Off") },
    { data: "low", label: t("Low") },
    { data: "lowest", label: t("Lowest") },
];
const fanOptions = [
    { data: "quiet", label: t("Quiet") },
    { data: "moderate", label: t("Moderate") },
    { data: "performance", label: t("Performance") },
];
const lavdOptions = [
    { data: "autopilot", label: t("Autopilot") },
    { data: "performance", label: t("Performance") },
];
const globalChoice = { data: "", label: t("Don't change") };
function EnvVarsModal({ initial, onSave, closeModal }) {
    const [value, setValue] = SP_REACT.useState(initial);
    return (SP_JSX.jsx(DFL.ConfirmModal, { strTitle: t("Environment Variables"), strDescription: t('Space-separated KEY=VALUE pairs; quote values with spaces, e.g. DXVK_CONFIG="dxgi.customDeviceDesc = GTX 480". Steam launch options win over these.'), strOKButtonText: t("Save"), onCancel: () => closeModal?.(), onOK: () => {
            onSave(value.trim());
            closeModal?.();
        }, children: SP_JSX.jsx(DFL.TextField, { label: t("Variables"), value: value, onChange: (event) => setValue(event.target.value) }) }));
}
function EnvVarsButton({ value, onSave }) {
    return (SP_JSX.jsx(DFL.PanelSectionRow, { children: SP_JSX.jsx(DFL.ButtonItem, { layout: "below", description: value ? value : t("None set"), onClick: () => DFL.showModal(SP_JSX.jsx(EnvVarsModal, { initial: value, onSave: onSave })), children: t("Environment Variables") }) }));
}
function XaliaToggle({ values, patch }) {
    return (SP_JSX.jsx(DFL.PanelSectionRow, { children: SP_JSX.jsx(DFL.ToggleField, { label: t("Xalia"), description: t("Proton's controller navigation for launchers. It costs CPU, so leave it off unless a game needs it."), checked: values.disableXalia === false, onChange: (on) => patch({ disableXalia: !on }) }) }));
}
/** Applies live: the backend re-syncs the running game's touchscreen on every save. */
function TouchField({ values, patch }) {
    return (SP_JSX.jsx(DFL.PanelSectionRow, { children: SP_JSX.jsx(DFL.ToggleField, { label: t("Touchscreen"), description: t("Turn it off to stop stray touches while the game runs. Applies at once."), checked: values.touchDisabled !== true, onChange: (on) => patch({ touchDisabled: !on }) }) }));
}
/** What the handheld has; an older backend that doesn't say counts as having everything. */
function hw(config) {
    return {
        fan: true,
        scheduler: true,
        touchscreen: true,
        padSwitch: true,
        upscaler: false,
        npuUpscaler: false,
        ...(config.hardware || {}),
    };
}
/** Per-game fan/scheduler overrides ("" = follow the global mode); only the ones this handheld has. */
function PerfFields({ config, values, patch }) {
    const has = hw(config);
    const perGameFan = [globalChoice, ...fanOptions];
    const perGameLavd = [globalChoice, ...lavdOptions];
    const fanValue = perGameFan.some((option) => option.data === String(values.fanMode ?? "")) ? String(values.fanMode ?? "") : "";
    const lavdValue = perGameLavd.some((option) => option.data === String(values.lavdMode ?? "")) ? String(values.lavdMode ?? "") : "";
    return (SP_JSX.jsxs(SP_JSX.Fragment, { children: [has.scheduler ? SP_JSX.jsx(SelectEdit, { label: t("CPU Scheduler"), value: lavdValue, options: perGameLavd, onChange: (id) => patch({ lavdMode: id }) }) : null, has.fan ? SP_JSX.jsx(SelectEdit, { label: t("Fan Curve"), value: fanValue, options: perGameFan, onChange: (id) => patch({ fanMode: id }) }) : null] }));
}
/** Applies live, like the touchscreen: the backend switches the pad when the game starts or stops. */
const gamepadTypeOptions = () => [
    { data: "", label: t("Steam Deck") },
    { data: "xb360", label: t("Xbox 360") },
    { data: "xbox-series", label: t("Xbox Series") },
    { data: "ds5", label: t("DualSense") },
];
function GamepadTypeField({ values, patch }) {
    const options = gamepadTypeOptions();
    const stored = String(values.gamepadType ?? "");
    const value = options.some((option) => option.data === stored) ? stored : "";
    return (SP_JSX.jsx(SelectEdit, { label: t("Controller Type"), description: t("What the game sees when Steam Input is off for it. Applies at once."), value: value, options: options, onChange: (id) => patch({ gamepadType: id }) }));
}
/** Lower Graphics and Steam's Game Resolution, which goes down and up along with it. Both are one
 * game's choice. */
function GraphicsFields({ config, appid, values, patch }) {
    const [resolution, showResolution] = SP_REACT.useState("");
    SP_REACT.useEffect(() => {
        showResolution("");
        let live = true;
        const unregister = registerForResolution(appid, (current) => {
            if (live)
                showResolution(current);
        });
        return () => {
            live = false;
            unregister();
        };
    }, [appid]);
    const screen = hw(config).screen;
    const pickResolution = (size) => {
        showResolution(size);
        setResolution(appid, size);
    };
    const stored = String(values.lowerGraphics ?? "auto");
    const level = graphicsOptions.some((option) => option.data === stored) ? stored : "";
    // Automatic only counts for a game it's known to upscale
    const automatic = values.upscaler === undefined && Boolean(automaticUpscaler(config.tweaks.global));
    const suits = useSuitsAutomatic(appid, automatic);
    const upscaled = automatic ? suits === true : Boolean(values.upscaler);
    return (SP_JSX.jsxs(SP_JSX.Fragment, { children: [SP_JSX.jsx(SelectEdit, { label: t("Lower Graphics"), description: level === "auto"
                    ? t("Automatic applies only the Engine.ini settings from Low in selected heavy Unreal games.")
                    : t("For games that are too heavy. Goes below the game's own Low, most of all in Unreal Engine games."), value: level, options: graphicsOptions, onChange: (next) => {
                    patch({ lowerGraphics: next });
                    if ((next === "auto" || !next) && (level === "auto" || !level))
                        return;
                    const size = resolutionFor(next === "auto" ? "" : String(next), screen, resolution, upscaled);
                    if (size)
                        pickResolution(size);
                } }), resolution ? (SP_JSX.jsx(SelectEdit, { label: t("Game Resolution"), description: upscaled && resolution !== DEFAULT
                    ? t("NeuralScale already fills the screen from a small picture. Set this to Default for a sharper one.")
                    : t("Steam's own setting. A smaller size runs faster. Leave it on Default with NeuralScale."), value: resolution, options: resolutionOptions(screen, resolution, t("Default")), onChange: (size) => pickResolution(String(size)) })) : null] }));
}
/** The tweak controls, shared by the This Game tab and the library context-menu modal. appid ""
 * is the Default every game starts from: the Proton pick, graphics, Mesa pin and controller type are
 * a single game's choices, so only the rest show there. */
function TweakFields({ config, appid, values, patch }) {
    // Proton pick is Steam's own per-game compat setting (see lib/compat.ts) — read live and
    // written straight back to Steam, so it mirrors the game-properties dropdown both ways.
    const [compatTools, setCompatTools] = SP_REACT.useState([]);
    const [currentTool, setCurrentTool] = SP_REACT.useState("");
    SP_REACT.useEffect(() => {
        setCompatTools([]);
        setCurrentTool("");
        if (!appid)
            return;
        let live = true;
        availableCompatTools(appid).then((tools) => {
            if (live)
                setCompatTools(tools);
        });
        const unregister = registerForCompatTool(appid, (tool) => {
            if (live)
                setCurrentTool(tool);
        });
        return () => {
            live = false;
            unregister();
        };
    }, [appid]);
    const compatOptions = [
        { data: "", label: t("Default") },
        ...compatTools.map((tool) => ({ data: tool.name, label: tool.label })),
    ];
    const compatValue = compatOptions.some((option) => option.data === currentTool) ? currentTool : "";
    const presets = config.fexProfiles || {};
    const storedProfile = values.fexProfile;
    const fexValue = storedProfile && presets[storedProfile] ? storedProfile : "default";
    const fexOptions = Object.entries(presets).map(([id, profile]) => ({ data: id, label: profile.label }));
    const storedLatency = String(values.audioLatency ?? "");
    const audioValue = audioLatencyOptions.some((option) => option.data === storedLatency) ? storedLatency : "";
    const mesaOptions = [{ data: "", label: t("Default") }, ...(config.mesaVersions || [])];
    const storedMesa = String(values.mesaVersion ?? "");
    const mesaValue = mesaOptions.some((option) => option.data === storedMesa) ? storedMesa : "";
    return (SP_JSX.jsxs(SP_JSX.Fragment, { children: [appid ? (SP_JSX.jsx(SelectEdit, { label: t("Proton Version"), description: t("What runs Windows games here. Try another one if the game won't start."), value: compatValue, options: compatOptions, onChange: (name) => {
                    setCurrentTool(String(name));
                    setCompatTool(appid, String(name));
                } })) : null, appid ? SP_JSX.jsx(GraphicsFields, { config: config, appid: appid, values: values, patch: patch }) : null, SP_JSX.jsx(SelectEdit, { label: t("FEX Preset"), description: t("How PC code is translated. Fast for more speed, Compatible if a game crashes or acts up."), value: fexValue, options: fexOptions, onChange: (id) => patch({ fexProfile: id }) }), appid && (config.mesaVersions || []).length > 0 ? (SP_JSX.jsx(SelectEdit, { label: t("Mesa Version"), description: t("The graphics driver. Try another one if things are drawn wrong."), value: mesaValue, options: mesaOptions, onChange: (id) => patch({ mesaVersion: id }) })) : null, SP_JSX.jsx(SelectEdit, { label: t("Audio Buffer"), description: t("Raise it if the sound crackles. The sound then comes a little later."), value: audioValue, options: audioLatencyOptions, onChange: (id) => patch({ audioLatency: id }) }), appid && hw(config).padSwitch ? SP_JSX.jsx(GamepadTypeField, { values: values, patch: patch }) : null, hw(config).touchscreen ? SP_JSX.jsx(TouchField, { values: values, patch: patch }) : null, SP_JSX.jsx(XaliaToggle, { values: values, patch: patch }), SP_JSX.jsx(EnvVarsButton, { value: String(values.envVars ?? ""), onSave: (next) => patch({ envVars: next }) })] }));
}

function gameDisplayName(game) {
    if (!game?.appid)
        return "";
    return game.name || t("App {appid}", { appid: game.appid });
}
// The backend lists every appmanifest in steamapps, tools included. app_type 4 = tool in
// Steam's appStore overview; this name pattern is the fallback when no overview exists.
const NON_GAME_NAME = /^(Proton[ 0-9]|Proton (Hotfix|EasyAntiCheat|BattlEye)|Steam Linux Runtime|Steamworks Common)/i;
function isGame(appid, name = "") {
    try {
        const overview = window.appStore?.GetAppOverviewByAppID?.(Number(appid));
        if (typeof overview?.app_type === "number")
            return overview.app_type !== 4;
    }
    catch (error) {
    }
    return !NON_GAME_NAME.test(name);
}
function installedSteamGames(config) {
    return (config.installedGames || [])
        .filter((game) => game?.appid && isGame(String(game.appid), game.name || ""))
        .map((game) => String(game.appid));
}
// Non-Steam shortcuts have no appmanifest, so only deckDesktopApps sees them. Their appids are
// unsigned and above 2^31, hence the >>> 0: some builds hand out the signed-int32 form.
function nonSteamShortcuts() {
    try {
        const ids = window.collectionStore?.deckDesktopApps?.apps;
        if (!ids?.values)
            return [];
        const shortcuts = [];
        for (const id of Array.from(ids.values())) {
            const appid = String(Number(id) >>> 0);
            if (!appid || appid === "0")
                continue;
            let name = "";
            try {
                name = window.appStore?.GetAppOverviewByAppID?.(Number(appid))?.display_name || "";
            }
            catch (error) {
            }
            shortcuts.push({ appid, name: name || t("App {appid}", { appid: appid }), nonSteam: true });
        }
        return shortcuts;
    }
    catch (error) {
        return [];
    }
}
function availableGames(config) {
    const games = new Map();
    for (const game of config.installedGames || []) {
        if (game?.appid && isGame(String(game.appid), game.name || "")) {
            games.set(String(game.appid), { appid: String(game.appid), name: game.name || t("App {appid}", { appid: game.appid }) });
        }
    }
    for (const shortcut of nonSteamShortcuts()) {
        games.set(shortcut.appid, shortcut);
    }
    // Saved tweaks keep a game listed even when the lookups above miss it, so existing
    // per-game config can never become unreachable.
    for (const [appid, game] of Object.entries(config.tweaks?.games || {})) {
        if (game && typeof game === "object" && !games.has(String(appid))) {
            games.set(String(appid), { appid: String(appid), name: game.name || t("App {appid}", { appid: appid }), nonSteam: Number(appid) >= 0x80000000 });
        }
    }
    return Array.from(games.values()).sort((a, b) => (a.nonSteam ? 1 : 0) - (b.nonSteam ? 1 : 0) || gameDisplayName(a).localeCompare(gameDisplayName(b)));
}
/** Is this game in the Game list? One that was removed isn't any more. */
const isListed = (config, appid) => availableGames(config).some((game) => game.appid === appid);
function editTargetOptions(games) {
    return [
        { data: "", label: t("Default") },
        ...games.map((game) => ({
            data: game.appid,
            label: game.nonSteam ? t("{name} · non-Steam", { name: gameDisplayName(game) }) : gameDisplayName(game),
        })),
    ];
}
function currentGame() {
    const running = DFL.Router?.MainRunningApp || window.Router?.MainRunningApp;
    const appid = running?.appid;
    if (!appid)
        return null;
    // Unsigned, like every other appid here: a shortcut's can come in the signed-int32 form.
    const id = String(Number(appid) >>> 0);
    if (id === "0")
        return null;
    let name = running?.display_name || running?.displayName || "";
    try {
        const details = window.appDetailsStore?.GetAppDetails?.(Number(id));
        name = details?.strDisplayName || details?.strName || details?.name || name;
    }
    catch (error) {
    }
    return { appid: id, name: name || t("App {appid}", { appid: id }) };
}

// Anything else in the panel that cares when a game starts or stops listens here, instead of
// polling for it.
const listeners = new Set();
function onGameLifetime(listener) {
    listeners.add(listener);
    return () => listeners.delete(listener);
}
// How long Steam gets to know what runs, after its UI came up or a game started.
const SETTLE_MS = 5000;
// Reports game start/stop to the backend, which owns the touchscreen tweak (touch.py). Covers
// every Steam launch, Proton or not, since the appid comes from Steam itself. Shortcut appids
// are unsigned above 2^31, hence the >>> 0 (see nonSteamShortcuts).
function registerTouchLifetime() {
    const report = (appid, running) => gameLifetime(appid, running).catch(() => { });
    // A plugin reload mid-game misses the start notification.
    const running = currentGame();
    if (running)
        report(running.appid, true);
    // The backend doesn't restart with Steam: a game that went down along with it never ended there.
    let timer;
    const look = () => {
        window.clearTimeout(timer);
        timer = window.setTimeout(() => runningGame(currentGame()?.appid ?? "").catch(() => { }), SETTLE_MS);
    };
    look();
    try {
        const handle = window.SteamClient?.GameSessions?.RegisterForAppLifetimeNotifications?.((update) => {
            const appid = Number(update?.unAppID) >>> 0;
            if (appid) {
                window.clearTimeout(timer);
                report(String(appid), !!update?.bRunning);
            }
            else {
                look();
            }
            for (const listener of listeners) {
                try {
                    listener();
                }
                catch (error) {
                }
            }
        });
        return () => {
            window.clearTimeout(timer);
            handle?.unregister?.();
        };
    }
    catch (error) {
        return () => window.clearTimeout(timer);
    }
}

// The panel fills whatever width the quick access menu has. It used to be pinned to the Deck's
// 316px with position: fixed, which broke on screens where Steam lays the menu out at another
// scale (the RP6: oversized text, controls cut off). Armada fixed the same container this way.
const styles = `
      .steamling-control-tabs {
        width: 100%;
        height: 95vh;
        min-width: 0;
        min-height: 0;
      }
      .steamling-control-tabs > div {
        height: 100%;
        min-height: 0;
      }
      .steamling-control-tabs > div > div:first-child::before {
        background: #0D141C;
        box-shadow: none;
        backdrop-filter: none;
      }
      .steamling-control-tabs .${DFL.gamepadTabbedPageClasses.TabContents},
      .steamling-control-tabs .${DFL.gamepadTabbedPageClasses.TabContentsScroll},
      .steamling-control-tabs .steamling-control-tab-content {
        min-width: 0;
      }
      .steamling-control-tabs .${DFL.gamepadTabbedPageClasses.TabContentsScroll} {
        padding-left: 0;
        padding-right: 0;
      }
      .steamling-control-tabs [role="tablist"] {
        display: flex;
        flex-wrap: nowrap;
        justify-content: center;
      }
      .steamling-control-tabs [role="tab"] {
        flex: 0 1 auto;
        min-width: 0;
        box-sizing: border-box;
        padding-left: 6px;
        padding-right: 6px;
        display: flex;
        align-items: center;
        justify-content: center;
      }
      .steamling-control-tabs [role="tab"] svg {
        display: block;
        flex: none;
        margin: 0;
      }
      .steamling-control-tabs .steamling-control-tab {
        display: flex;
        align-items: center;
        gap: 6px;
        min-width: 0;
        font-size: 14px;
        font-weight: 500;
        letter-spacing: normal;
        line-height: 20px;
        text-transform: none;
        white-space: nowrap;
      }
      .steamling-control-tabs .steamling-control-tab > span {
        overflow: hidden;
        text-overflow: ellipsis;
      }
      /* Room under each tab's last line: the 95vh box can reach past the bottom of the screen
         under the menu's own header, and the last line would sit off it. */
      .steamling-control-tabs .steamling-control-tab-content {
        padding-bottom: calc(24px + 8vh);
      }
      .steamling-control-tabs .steamling-log {
        font-family: monospace;
        font-size: 10px;
        line-height: 14px;
        overflow-wrap: anywhere;
        white-space: pre-wrap;
      }
    `;

function clone(obj) {
    return JSON.parse(JSON.stringify(obj));
}
// Decimal units, the way Steam and file managers show sizes.
function formatBytes(bytes) {
    if (bytes < 1e6)
        return `${Math.max(0, Math.round(bytes / 1e3))} KB`;
    if (bytes < 1e9)
        return `${Math.round(bytes / 1e6)} MB`;
    return `${(bytes / 1e9).toFixed(1)} GB`;
}
// A date and time from the backend (ISO 8601, UTC) in local time, with the month as a word so the
// day and month can't be read the wrong way round.
function formatDate(iso) {
    const d = new Date(iso);
    if (isNaN(d.getTime()))
        return iso;
    return d.toLocaleString(undefined, { day: "numeric", month: "short", year: "numeric", hour: "2-digit", minute: "2-digit" });
}
// What a failed backend call says, without the "Error: " and "[Errno 28] " the runtime puts in
// front of it.
function errorText(error) {
    return String(error?.message ?? error).replace(/^(\w*Error|Exception): /, "").replace(/^\[Errno \d+\] /, "");
}

function options(side) {
    return [
        { data: "", label: side === "left" ? t("L4 (Steam)") : t("R4 (Steam)") },
        { data: "Confirm", label: t("Confirm") },
        { data: "Back", label: t("Back") },
        { data: "South", label: t("A") },
        { data: "East", label: t("B") },
        { data: "West", label: t("X") },
        { data: "North", label: t("Y") },
        { data: "LeftBumper", label: t("L1 / LB") },
        { data: "RightBumper", label: t("R1 / RB") },
        { data: "LeftStick", label: t("L3") },
        { data: "RightStick", label: t("R3") },
        { data: "Select", label: t("Select / View") },
        { data: "Start", label: t("Start / Menu") },
    ];
}
// Left as a back button, a paddle does nothing until a game's Steam Input layout uses it.
const paddleNote = (pick) => (pick ? undefined : t("Set it per game in Steam Input."));
function BackPaddles() {
    const [status, setStatus] = SP_REACT.useState(null);
    const [error, setError] = SP_REACT.useState("");
    SP_REACT.useEffect(() => {
        paddleStatus().then(setStatus).catch(() => { });
    }, []);
    if (!status?.pad)
        return null;
    const save = (left, right) => {
        setError("");
        setStatus({ ...status, left, right });
        setPaddles(left, right)
            .then(setStatus)
            .catch((err) => setError(errorText(err)));
    };
    const unify = (unified) => {
        setError("");
        setStatus({ ...status, unified });
        setFaceUnified(unified)
            .then(setStatus)
            .catch((err) => setError(errorText(err)));
    };
    // Only worth offering where the print and Steam disagree, or to turn it back off.
    const showFace = status.letters === "nintendo" || status.unified;
    if (!showFace && !status.available)
        return null;
    return (SP_JSX.jsxs(DFL.PanelSection, { title: t("BUTTONS"), children: [showFace ? (SP_JSX.jsx(DFL.PanelSectionRow, { children: SP_JSX.jsx(DFL.ToggleField, { label: t("Menus Follow the Letters"), description: t("In Steam's menus the printed A confirms and B goes back. Games keep the layout they expect."), checked: status.unified, onChange: unify }) })) : null, status.available ? (SP_JSX.jsxs(SP_JSX.Fragment, { children: [SP_JSX.jsx(SelectEdit, { label: t("Left Paddle"), description: paddleNote(status.left), value: status.left, options: options("left"), onChange: (v) => save(String(v), status.right) }), SP_JSX.jsx(SelectEdit, { label: t("Right Paddle"), description: paddleNote(status.right), value: status.right, options: options("right"), onChange: (v) => save(status.left, String(v)) })] })) : null, SP_JSX.jsx(Problem, { children: error })] }));
}

function instruction(s) {
    if (s.kind === "trigger") {
        return s.stage === "release"
            ? t("Let go of the {control} and keep your hands off", { control: s.control?.toLowerCase() ?? "" })
            : t("Press the {control} all the way in and hold it", { control: s.control?.toLowerCase() ?? "" });
    }
    return s.stage === "release"
        ? t("Let go of the {control} and keep your hands off", { control: s.control?.toLowerCase() ?? "" })
        : t("Push the {control} fully {direction} and hold it there", { control: s.control?.toLowerCase() ?? "", direction: s.direction ?? "" });
}
const reading = (value) => Math.round(value * 100);
const PAD = 104;
/** Where a stick is, as a dot in its circle: middle at rest, on the rim at a full push. */
function Stick$1({ label, x, y }) {
    const middle = PAD / 2;
    const reach = middle - 7;
    return (SP_JSX.jsxs("div", { style: { textAlign: "center" }, children: [SP_JSX.jsxs("svg", { width: PAD, height: PAD, viewBox: `0 0 ${PAD} ${PAD}`, style: { display: "block", margin: "0 auto 6px" }, children: [SP_JSX.jsx("circle", { cx: middle, cy: middle, r: reach, fill: "#ffffff0d", stroke: "#ffffff40" }), SP_JSX.jsx("path", { d: `M${middle} 7v${reach * 2}M7 ${middle}h${reach * 2}`, stroke: "#ffffff1f" }), SP_JSX.jsx("circle", { cx: middle + x * reach, cy: middle + y * reach, r: "6", fill: "#1a9fff" })] }), SP_JSX.jsx("div", { style: { fontSize: "14px" }, children: label }), SP_JSX.jsx(Note, { children: `${reading(x)}, ${reading(y)}` })] }));
}
function Trigger({ label, value }) {
    return (SP_JSX.jsxs("div", { style: { marginBottom: "12px" }, children: [SP_JSX.jsxs("div", { style: { display: "flex", justifyContent: "space-between", fontSize: "14px", marginBottom: "6px" }, children: [SP_JSX.jsx("span", { children: label }), SP_JSX.jsx("span", { children: `${reading(value)}%` })] }), SP_JSX.jsx(DFL.ProgressBar, { nProgress: reading(value), nTransitionSec: 0 })] }));
}
function LiveReadings({ live }) {
    if (!live)
        return null;
    return (SP_JSX.jsxs("div", { style: { display: "flex", alignItems: "center", gap: "28px", margin: "16px 0 4px" }, children: [SP_JSX.jsx(Stick$1, { label: t("Left Stick"), x: live.lx, y: live.ly }), SP_JSX.jsx(Stick$1, { label: t("Right Stick"), x: live.rx, y: live.ry }), SP_JSX.jsxs("div", { style: { flex: 1 }, children: [SP_JSX.jsx(Trigger, { label: t("Left Trigger"), value: live.lt }), SP_JSX.jsx(Trigger, { label: t("Right Trigger"), value: live.rt })] })] }));
}
function CalibrationModal({ closeModal }) {
    const [status, setStatus] = SP_REACT.useState(null);
    const [message, setMessage] = SP_REACT.useState("");
    const [busy, setBusy] = SP_REACT.useState(false);
    const phaseRef = SP_REACT.useRef("idle");
    phaseRef.current = status?.phase || "idle";
    // also the backend's watchdog heartbeat (calibration.py WATCHDOG_S)
    SP_REACT.useEffect(() => {
        let cancelled = false;
        let inFlight = false;
        const tick = async () => {
            if (inFlight)
                return;
            inFlight = true;
            try {
                const next = await calibrationStatus();
                if (!cancelled)
                    setStatus(next);
            }
            catch (error) {
                if (!cancelled)
                    setMessage(errorText(error));
            }
            finally {
                inFlight = false;
            }
        };
        tick();
        const timer = window.setInterval(tick, 100);
        return () => {
            cancelled = true;
            window.clearInterval(timer);
            if (phaseRef.current !== "idle")
                calibrationCancel().catch(() => { });
        };
    }, []);
    const run = async (action) => {
        if (busy)
            return;
        setBusy(true);
        setMessage("");
        try {
            setStatus(await action());
        }
        catch (error) {
            setMessage(errorText(error));
        }
        finally {
            setBusy(false);
        }
    };
    const phase = status?.phase || "idle";
    const error = message || status?.error || "";
    return (SP_JSX.jsxs(DFL.ModalRoot, { closeModal: phase === "capture" ? undefined : closeModal, bDisableBackgroundDismiss: phase !== "idle", children: [SP_JSX.jsx(ModalTitle, { children: t("Controller Calibration") }), !status ? (SP_JSX.jsx("div", { children: t("Loading…") })) : !status.available ? (SP_JSX.jsx("div", { children: t("This device's gamepad driver does not support calibration.") })) : phase === "capture" ? (SP_JSX.jsxs(SP_JSX.Fragment, { children: [SP_JSX.jsx(Note, { children: t("Step {n} of {total}. The controller is paused for Steam until this finishes.", { n: status.step + 1, total: status.steps }) }), SP_JSX.jsx("div", { style: { fontSize: "20px", margin: "16px 0" }, children: instruction(status) }), SP_JSX.jsx(DFL.ProgressBar, { nProgress: Math.round(status.progress * 100), nTransitionSec: 0 }), SP_JSX.jsx(LiveReadings, { live: status.live }), SP_JSX.jsx(ModalButtons, { children: SP_JSX.jsx(DFL.DialogButton, { onClick: () => run(calibrationCancel), children: t("Cancel") }) })] })) : phase === "review" ? (SP_JSX.jsxs(SP_JSX.Fragment, { children: [SP_JSX.jsx("div", { children: t("The new calibration is on. Check that each stick reaches the rim and comes back to the middle, and that the triggers go from 0 to 100%. Save keeps it across restarts.") }), SP_JSX.jsx(LiveReadings, { live: status.live }), SP_JSX.jsxs(ModalButtons, { children: [SP_JSX.jsx(DFL.DialogButton, { disabled: busy, onClick: () => run(calibrationSave), children: t("Save") }), SP_JSX.jsx(DFL.DialogButton, { disabled: busy, onClick: () => run(calibrationCancel), children: t("Discard") })] })] })) : (SP_JSX.jsxs(SP_JSX.Fragment, { children: [SP_JSX.jsxs("div", { children: [status.saved ? t("A saved calibration is in use.") : t("Using the driver defaults."), " ", t("Start walks each stick and trigger to its edge and back. Steam ignores the controller meanwhile, so use the touchscreen to cancel.")] }), SP_JSX.jsx(LiveReadings, { live: status.live }), SP_JSX.jsxs(ModalButtons, { children: [SP_JSX.jsx(DFL.DialogButton, { disabled: busy, onClick: () => run(calibrationStart), children: t("Start") }), SP_JSX.jsx(DFL.DialogButton, { disabled: busy || !status.saved, onClick: () => run(calibrationReset), children: t("Reset to Defaults") }), SP_JSX.jsx(DFL.DialogButton, { disabled: busy, onClick: () => closeModal?.(), children: t("Close") })] })] })), SP_JSX.jsx(Problem, { children: error })] }));
}
function Calibration() {
    // Hidden where the gamepad driver has no calibration parameters (an AYANEO or KONKR pad).
    const [available, setAvailable] = SP_REACT.useState(null);
    SP_REACT.useEffect(() => {
        calibrationStatus()
            .then((status) => setAvailable(status.available))
            .catch(() => setAvailable(false));
    }, []);
    if (!available)
        return null;
    return (SP_JSX.jsx(DFL.PanelSection, { title: t("CALIBRATION"), children: SP_JSX.jsx(DFL.PanelSectionRow, { children: SP_JSX.jsx(DFL.ButtonItem, { layout: "below", description: t("The sticks' center and range, and the triggers' travel."), onClick: () => DFL.showModal(SP_JSX.jsx(CalibrationModal, {})), children: t("Calibrate Controller") }) }) }));
}

// SliderField has only onChange, so commits are debounced. The pending value lives in
// a ref so the unmount flush always sees the latest edit, not a stale first-render one.
const COMMIT_DELAY = 350;
// What one press of the D-pad moves a slider by. By single steps, the color alone takes 359.
const STEP = 5;
// Hardware brightness is 0-255; the slider shows percent so it reads like the other two.
const briToPercent = (bri) => Math.round((bri / 255) * 100);
const percentToBri = (percent) => Math.round((percent / 100) * 255);
// What a slider runs through, painted on its own track: a prop of Steam's slider that Decky's types
// don't list. A Steam without it shows its plain blue track.
const painted = (background) => ({ trackStyleOverride: { background }, trackForegroundVisible: false });
const SPECTRUM = "linear-gradient(to right, hsl(0,100%,50%), hsl(60,100%,50%), hsl(120,100%,50%), " +
    "hsl(180,100%,50%), hsl(240,100%,50%), hsl(300,100%,50%), hsl(360,100%,50%))";
function ColorControls({ hsv, brightness, onCommit }) {
    const [hue, saturation] = hsv;
    const [localH, setLocalH] = SP_REACT.useState(hsv[0]);
    const [localS, setLocalS] = SP_REACT.useState(hsv[1]);
    const [localBri, setLocalBri] = SP_REACT.useState(brightness);
    const pending = SP_REACT.useRef(null);
    const onCommitRef = SP_REACT.useRef(onCommit);
    onCommitRef.current = onCommit;
    // A commit response landing mid-drag would otherwise snap the slider backwards.
    SP_REACT.useEffect(() => { if (!pending.current)
        setLocalH(hsv[0]); }, [hue]);
    SP_REACT.useEffect(() => { if (!pending.current)
        setLocalS(hsv[1]); }, [saturation]);
    SP_REACT.useEffect(() => { if (!pending.current)
        setLocalBri(brightness); }, [brightness]);
    const schedule = (h, s, bri) => {
        setLocalH(h);
        setLocalS(s);
        setLocalBri(bri);
        pending.current = { hsv: [h, s, 100], bri };
    };
    SP_REACT.useEffect(() => {
        if (pending.current === null)
            return;
        const snapshot = pending.current;
        const timer = window.setTimeout(() => {
            pending.current = null;
            onCommitRef.current(snapshot.hsv, snapshot.bri);
        }, COMMIT_DELAY);
        return () => window.clearTimeout(timer);
    }, [localH, localS, localBri]);
    // QAM unmounts on close; flush any edit still in the debounce window.
    SP_REACT.useEffect(() => () => {
        if (pending.current !== null) {
            const snapshot = pending.current;
            pending.current = null;
            onCommitRef.current(snapshot.hsv, snapshot.bri);
        }
    }, []);
    const setHue = (h) => schedule(h, localS, localBri);
    const setSaturation = (s) => schedule(localH, s, localBri);
    const setBrightness = (b) => schedule(localH, localS, b);
    return (SP_JSX.jsxs(SP_JSX.Fragment, { children: [SP_JSX.jsx(DFL.PanelSectionRow, { children: SP_JSX.jsx(DFL.SliderField, { label: t("Color"), value: localH, min: 0, max: 359, step: STEP, validValues: "range", onChange: setHue, ...painted(SPECTRUM) }) }), SP_JSX.jsx(DFL.PanelSectionRow, { children: SP_JSX.jsx(DFL.SliderField, { label: t("Saturation"), value: localS, min: 0, max: 100, step: STEP, showValue: true, validValues: "range", valueSuffix: "%", onChange: setSaturation, ...painted(`linear-gradient(to right, hsl(0,0%,100%), hsl(${localH},100%,50%))`) }) }), SP_JSX.jsx(DFL.PanelSectionRow, { children: SP_JSX.jsx(DFL.SliderField, { label: t("Brightness"), value: briToPercent(localBri), min: 0, max: 100, step: STEP, showValue: true, validValues: "range", valueSuffix: "%", onChange: (percent) => setBrightness(percentToBri(percent)), ...painted(`linear-gradient(to right, hsl(0,0%,0%), hsl(${localH},${localS}%,50%))`) }) })] }));
}

/** The gyro row, or null on a handheld without a switch for it. Off or on means restarting
 * InputPlumber, so the controller drops out for a second. */
function useGyro() {
    const [status, setStatus] = SP_REACT.useState(null);
    const [busy, setBusy] = SP_REACT.useState(false);
    const [error, setError] = SP_REACT.useState("");
    SP_REACT.useEffect(() => {
        gyroStatus().then(setStatus).catch(() => { });
    }, []);
    if (!status?.available)
        return null;
    const toggle = (enabled) => {
        setError("");
        setBusy(true);
        setStatus({ ...status, enabled });
        setGyro(enabled)
            .then(setStatus)
            .catch((err) => {
            setError(errorText(err));
            gyroStatus().then(setStatus).catch(() => { });
        })
            .finally(() => setBusy(false));
    };
    return (SP_JSX.jsxs(SP_JSX.Fragment, { children: [SP_JSX.jsx(DFL.PanelSectionRow, { children: SP_JSX.jsx(DFL.ToggleField, { label: t("Gyro"), description: t("Tilt aiming, set up per game in Steam's controller settings. Switching it restarts the controller for a moment."), checked: status.enabled, disabled: busy, onChange: toggle }) }), SP_JSX.jsx(Problem, { children: error })] }));
}

const STRENGTHS = [25, 50, 75, 100];
/** The rumble rows, or null on a handheld without any. */
function useRumble() {
    const [rumble, setRumbleState] = SP_REACT.useState(null);
    const [error, setError] = SP_REACT.useState("");
    const timer = SP_REACT.useRef(undefined);
    // The setting still waiting for the slider to settle, so closing the menu mid-drag saves it.
    const pending = SP_REACT.useRef(null);
    SP_REACT.useEffect(() => {
        rumbleStatus().then(setRumbleState).catch((err) => setError(errorText(err)));
        return () => {
            window.clearTimeout(timer.current);
            if (pending.current)
                setRumble(pending.current.enabled, pending.current.strength).catch(() => { });
        };
    }, []);
    if (!rumble || (!rumble.canSwitch && !rumble.canScale))
        return null;
    // Shown at once, written once the slider settles: dragging it fires onChange per notch.
    const save = (enabled, strength) => {
        setError("");
        setRumbleState({ ...rumble, enabled, strength });
        pending.current = { enabled, strength };
        window.clearTimeout(timer.current);
        timer.current = window.setTimeout(() => {
            pending.current = null;
            setRumble(enabled, strength)
                // unless the slider has moved on since
                .then((next) => {
                if (!pending.current)
                    setRumbleState(next);
            })
                .catch((err) => setError(errorText(err)));
        }, 300);
    };
    const index = Math.max(0, STRENGTHS.indexOf(rumble.strength));
    return (SP_JSX.jsxs(SP_JSX.Fragment, { children: [rumble.canSwitch ? (SP_JSX.jsx(DFL.PanelSectionRow, { children: SP_JSX.jsx(DFL.ToggleField, { label: t("Rumble"), checked: rumble.enabled, onChange: (on) => save(on, rumble.strength) }) })) : null, rumble.canScale ? (SP_JSX.jsx(DFL.PanelSectionRow, { children: SP_JSX.jsx(DFL.SliderField, { label: t("Rumble Strength"), value: index, min: 0, max: STRENGTHS.length - 1, step: 1, notchCount: STRENGTHS.length, notchLabels: STRENGTHS.map((pct, i) => ({ notchIndex: i, label: `${pct}%` })), notchTicksVisible: true, disabled: rumble.canSwitch && !rumble.enabled, onChange: (i) => save(rumble.enabled, STRENGTHS[i] ?? 100) }) })) : null, SP_JSX.jsx(Problem, { children: error })] }));
}

const deadzones = [50, 75, 100, 150, 200, 300];
const outers = [100, 95, 90, 85, 80];
function Stick({ label, stick, value, save }) {
    const dzOptions = deadzones.map((pct) => ({
        data: pct,
        label: pct === 100 ? t("Calibrated") : `${pct}%`,
    }));
    const outerOptions = outers.map((pct) => ({
        data: pct,
        label: `${pct}%`,
    }));
    return (SP_JSX.jsxs(SP_JSX.Fragment, { children: [SP_JSX.jsx(SelectEdit, { label: t("{stick} Dead Zone", { stick: label }), value: value.deadzone, options: dzOptions, onChange: (pct) => save(stick, { ...value, deadzone: Number(pct) }) }), SP_JSX.jsx(SelectEdit, { label: t("{stick} Full Tilt", { stick: label }), value: value.outer, options: outerOptions, onChange: (pct) => save(stick, { ...value, outer: Number(pct) }) })] }));
}
function StickResponse() {
    const [status, setStatus] = SP_REACT.useState(null);
    const [error, setError] = SP_REACT.useState("");
    SP_REACT.useEffect(() => {
        tuningStatus().then(setStatus).catch((err) => setError(errorText(err)));
    }, []);
    if (!status?.available)
        return null;
    const save = (stick, next) => {
        setError("");
        setStatus({ ...status, [stick]: next });
        setTuning(stick, next.deadzone, next.outer)
            .then(setStatus)
            .catch((err) => setError(errorText(err)));
    };
    return (SP_JSX.jsxs(DFL.PanelSection, { title: t("STICK RESPONSE"), children: [SP_JSX.jsx(Note, { children: t("Dead zone is how far a stick moves before it counts. Full tilt is how far you push it to reach 100%. Both apply everywhere.") }), SP_JSX.jsx(Stick, { label: t("Left"), stick: "left", value: status.left, save: save }), SP_JSX.jsx(Stick, { label: t("Right"), stick: "right", value: status.right, save: save }), SP_JSX.jsx(Problem, { children: error })] }));
}

function hsvToRgb(h, s, v) {
    const hh = ((h % 360) + 360) % 360;
    const ss = Math.max(0, Math.min(100, s)) / 100;
    const vv = Math.max(0, Math.min(100, v)) / 100;
    const c = vv * ss;
    const x = c * (1 - Math.abs(((hh / 60) % 2) - 1));
    const m = vv - c;
    let r = 0;
    let g = 0;
    let b = 0;
    if (hh < 60)
        [r, g, b] = [c, x, 0];
    else if (hh < 120)
        [r, g, b] = [x, c, 0];
    else if (hh < 180)
        [r, g, b] = [0, c, x];
    else if (hh < 240)
        [r, g, b] = [0, x, c];
    else if (hh < 300)
        [r, g, b] = [x, 0, c];
    else
        [r, g, b] = [c, 0, x];
    return [Math.round((r + m) * 255), Math.round((g + m) * 255), Math.round((b + m) * 255)];
}
function rgbToHsv(r, g, b) {
    const rr = r / 255;
    const gg = g / 255;
    const bb = b / 255;
    const max = Math.max(rr, gg, bb);
    const min = Math.min(rr, gg, bb);
    const delta = max - min;
    let h = 0;
    let s = 0;
    const v = max;
    if (delta !== 0) {
        s = delta / max;
        if (max === rr)
            h = ((gg - bb) / delta + (gg < bb ? 6 : 0)) / 6;
        else if (max === gg)
            h = ((bb - rr) / delta + 2) / 6;
        else
            h = ((rr - gg) / delta + 4) / 6;
    }
    return [Math.round(h * 360), Math.round(s * 100), Math.round(v * 100)];
}

// Stored RGB holds the full-value color; the kernel multicolor class scales each
// channel by brightness/max_brightness, so dimming is linear and the color survives.
function sendColor(side, hsv, brightness) {
    const [r, g, b] = hsvToRgb(hsv[0], hsv[1], 100);
    return setLed(side, r, g, b, brightness);
}
function sideHsv(side) {
    return rgbToHsv(side.r, side.g, side.b);
}
function Controller(props) {
    return (SP_JSX.jsxs(SP_JSX.Fragment, { children: [SP_JSX.jsx(Calibration, {}), SP_JSX.jsx(StickResponse, {}), SP_JSX.jsx(BackPaddles, {}), SP_JSX.jsx(RumbleAndGyro, {}), props.config.led.available && SP_JSX.jsx(StickLights, { ...props })] }));
}
function RumbleAndGyro() {
    const rumble = useRumble();
    const gyro = useGyro();
    if (!rumble && !gyro)
        return null;
    return (SP_JSX.jsxs(DFL.PanelSection, { title: rumble && gyro ? t("RUMBLE AND GYRO") : rumble ? t("RUMBLE") : t("GYRO"), children: [rumble, gyro] }));
}
function StickLights({ config, setConfig, reload }) {
    const led = config.led;
    const leftHsv = sideHsv(led.left);
    const rightHsv = sideHsv(led.right);
    const [error, setError] = SP_REACT.useState("");
    // The lights go back to what they are if a change fails, and it's said why.
    const apply = (change) => {
        setError("");
        change
            .then((next) => setConfig((cur) => (cur ? { ...cur, led: next } : cur)))
            .catch((err) => {
            setError(errorText(err));
            reload();
        });
    };
    const commit = (side) => (hsv, brightness) => apply(sendColor(side, hsv, brightness));
    const toggle = (setter) => (on) => apply(setter(on));
    // Battery mode keeps these colours while the charge is healthy, so they stay on screen with it.
    return (SP_JSX.jsxs(SP_JSX.Fragment, { children: [SP_JSX.jsxs(DFL.PanelSection, { title: t("STICK LIGHTS"), children: [SP_JSX.jsx(DFL.PanelSectionRow, { children: SP_JSX.jsx(DFL.ToggleField, { label: t("Lights"), checked: led.enabled, onChange: toggle(setLedEnabled) }) }), SP_JSX.jsx(Problem, { children: error }), led.enabled ? (SP_JSX.jsxs(SP_JSX.Fragment, { children: [SP_JSX.jsx(DFL.PanelSectionRow, { children: SP_JSX.jsx(DFL.ToggleField, { label: t("Show Battery Level"), description: t("Yellow, orange and red as it runs low, amber while it charges, and your colors the rest of the time."), checked: led.battery, onChange: toggle(setLedBattery) }) }), SP_JSX.jsx(DFL.PanelSectionRow, { children: SP_JSX.jsx(DFL.ToggleField, { label: t("Link Left & Right"), description: t("One color for both sticks."), checked: led.linked, onChange: toggle(setLedLinked) }) }), led.linked ? SP_JSX.jsx(ColorControls, { hsv: leftHsv, brightness: led.left.brightness, onCommit: commit("both") }) : null] })) : null] }), led.enabled && !led.linked ? (SP_JSX.jsxs(SP_JSX.Fragment, { children: [SP_JSX.jsx(DFL.PanelSection, { title: t("LEFT STICK"), children: SP_JSX.jsx(ColorControls, { hsv: leftHsv, brightness: led.left.brightness, onCommit: commit("left") }) }), SP_JSX.jsx(DFL.PanelSection, { title: t("RIGHT STICK"), children: SP_JSX.jsx(ColorControls, { hsv: rightHsv, brightness: led.right.brightness, onCommit: commit("right") }) })] })) : null] }));
}

// Replaces the stock "Add a Non-Steam Game" flow: Steam's file browser cannot open a new
// window under the Plasma Mobile X11 session, so Decky's in-UI picker feeds this instead.
const WINDOWS_EXE = /\.(exe|bat|msi)$/i;
// Constant internal name from proton-cachyos' compatibilitytool.vdf; survives version bumps.
const PROTON_TOOL = "proton-cachyos";
function isWindowsExe(path) {
    return WINDOWS_EXE.test(path);
}
function defaultShortcutName(path) {
    const base = path.split("/").pop() || path;
    const cleaned = base.replace(/\.[^.]+$/, "").replace(/_+/g, " ").trim();
    return cleaned || base;
}
const quote = (value) => `"${value.replace(/"/g, '\\"')}"`;
async function addShortcut(name, path, useProton) {
    const apps = window.SteamClient?.Apps;
    if (!apps?.AddShortcut)
        throw new Error("Steam shortcut API unavailable");
    const dir = path.slice(0, path.lastIndexOf("/") + 1) || "/";
    const appId = await apps.AddShortcut(name, path, "", "");
    if (typeof appId !== "number" || !appId)
        throw new Error("Steam refused to create the shortcut");
    apps.SetShortcutName?.(appId, name);
    apps.SetShortcutExe?.(appId, quote(path));
    apps.SetShortcutStartDir?.(appId, quote(dir));
    if (useProton)
        apps.SpecifyCompatTool?.(appId, PROTON_TOOL);
    ensureLaunchWrapper(String(appId >>> 0));
    return appId;
}

function AddGameModal({ path, closeModal }) {
    const [name, setName] = SP_REACT.useState(defaultShortcutName(path));
    const [proton, setProton] = SP_REACT.useState(isWindowsExe(path));
    const [busy, setBusy] = SP_REACT.useState(false);
    const submit = async () => {
        if (busy || !name.trim())
            return;
        setBusy(true);
        try {
            await addShortcut(name.trim(), path, proton);
            toaster.toast({ title: t("Added to library"), body: name.trim() });
            closeModal?.();
        }
        catch (error) {
            toaster.toast({ title: t("Could not add game"), body: errorText(error) });
            setBusy(false);
        }
    };
    return (SP_JSX.jsxs(DFL.ConfirmModal, { strTitle: t("Add Non-Steam Game"), strDescription: path, strOKButtonText: busy ? t("Adding…") : t("Add to Library"), bOKDisabled: busy || !name.trim(), onCancel: () => closeModal?.(), onOK: submit, children: [SP_JSX.jsx(DFL.TextField, { label: t("Name"), value: name, disabled: busy, onChange: (event) => setName(event.target.value) }), SP_JSX.jsx(DFL.ToggleField, { label: t("Launch with Proton"), description: t("Needed for Windows games (.exe)"), checked: proton, disabled: busy, onChange: setProton })] }));
}
function AddGameSection() {
    const pick = async () => {
        try {
            // 0 = FileSelectionType.FILE (const enum in @decky/api typings, no runtime export).
            const result = await openFilePicker(0, "/home/deck", true, true);
            if (result?.path)
                DFL.showModal(SP_JSX.jsx(AddGameModal, { path: result.path }));
        }
        catch (error) {
            // Picker closed without a selection.
        }
    };
    return (SP_JSX.jsx(DFL.PanelSection, { title: t("LIBRARY"), children: SP_JSX.jsx(DFL.PanelSectionRow, { children: SP_JSX.jsx(DFL.ButtonItem, { layout: "below", description: t("A Windows .exe, or a Linux program or script."), onClick: pick, children: t("Add Non-Steam Game") }) }) }));
}

// The share is guest-writable and covers the whole home folder, so the trade is spelled out
// rather than buried: same warning the Steamling Tools menu shows before it flips the switch.
function ShareConfirmModal({ onConfirm, closeModal }) {
    const [running, setRunning] = SP_REACT.useState(false);
    const runningRef = SP_REACT.useRef(false);
    runningRef.current = running;
    const start = async () => {
        if (runningRef.current)
            return;
        setRunning(true);
        await onConfirm();
        closeModal?.();
    };
    return (SP_JSX.jsx(DFL.ConfirmModal, { strTitle: t("Share Files over the Network"), strDescription: running
            ? t("Starting…")
            : t("Anyone on the same network can read and write every file in your home folder: games, saves and emulator settings, but also your Steam login and SSH keys. There is no password. Only turn this on at home."), strOKButtonText: running ? t("Starting…") : t("Turn On Sharing"), bDestructiveWarning: true, bOKDisabled: running, bCancelDisabled: running, bDisableBackgroundDismiss: true, onCancel: () => {
            if (!runningRef.current)
                closeModal?.();
        }, onOK: start }));
}
/** The network half of the FILE TRANSFER section. */
function FileSharing() {
    const [share, setShareState] = SP_REACT.useState(null);
    const [busy, setBusy] = SP_REACT.useState(false);
    const [status, setStatus] = SP_REACT.useState("");
    const [readError, setReadError] = SP_REACT.useState("");
    const busyRef = SP_REACT.useRef(false);
    busyRef.current = busy;
    const visible = useQamVisible();
    // Polled only while the menu is open; reopening refreshes at once.
    SP_REACT.useEffect(() => {
        if (!visible)
            return;
        let cancelled = false;
        const refresh = async () => {
            if (busyRef.current)
                return;
            try {
                const next = await shareStatus();
                if (cancelled || busyRef.current)
                    return;
                setShareState(next);
                setReadError("");
            }
            catch (error) {
                if (!cancelled)
                    setReadError(errorText(error));
            }
        };
        refresh();
        const timer = window.setInterval(refresh, 5000);
        return () => {
            cancelled = true;
            window.clearInterval(timer);
        };
    }, [visible]);
    const run = async (action) => {
        if (busyRef.current)
            return;
        setBusy(true);
        setStatus("");
        try {
            setShareState(await action());
        }
        catch (error) {
            setStatus(errorText(error));
        }
        finally {
            setBusy(false);
        }
    };
    const checking = readError || t("Checking…");
    return (SP_JSX.jsxs(SP_JSX.Fragment, { children: [share && !share.installed ? (SP_JSX.jsx(DFL.PanelSectionRow, { children: SP_JSX.jsx(DFL.ButtonItem, { layout: "below", description: t("Adds Samba, a 7.4 MB download, and installs any updates that are waiting. Nothing is shared until you turn it on."), disabled: busy, onClick: () => run(installSamba), children: busy ? t("Installing…") : t("Install File Sharing") }) })) : (SP_JSX.jsx(DFL.PanelSectionRow, { children: SP_JSX.jsx(DFL.ToggleField, { label: t("Share My Home Folder"), description: !share
                        ? checking
                        : share.on
                            ? t("Open smb://steamling.local on another computer and connect as Guest.")
                            : t("Copy files from another computer on your network."), checked: !!share?.on, disabled: busy || !share, onChange: (on) => {
                        if (busyRef.current)
                            return;
                        if (on)
                            DFL.showModal(SP_JSX.jsx(ShareConfirmModal, { onConfirm: () => run(() => setShare(true)) }));
                        else
                            run(() => setShare(false));
                    } }) })), SP_JSX.jsx(Problem, { children: status })] }));
}

// Same warning the Steamling Tools menu shows: every image ships the same default password.
function SshConfirmModal({ onConfirm, closeModal }) {
    const [running, setRunning] = SP_REACT.useState(false);
    const runningRef = SP_REACT.useRef(false);
    runningRef.current = running;
    const start = async () => {
        if (runningRef.current)
            return;
        setRunning(true);
        await onConfirm();
        closeModal?.();
    };
    return (SP_JSX.jsx(DFL.ConfirmModal, { strTitle: t("Allow SSH Logins"), strDescription: running
            ? t("Starting…")
            : t("Anyone on the same network can then log in with an account password, and Steamling ships a well-known default one. If you have not changed it yet, do that first: open Konsole in desktop mode and run passwd. It stays on, across reboots, until you turn it off here."), strOKButtonText: running ? t("Starting…") : t("Turn On SSH"), bDestructiveWarning: true, bOKDisabled: running, bCancelDisabled: running, bDisableBackgroundDismiss: true, onCancel: () => {
            if (!runningRef.current)
                closeModal?.();
        }, onOK: start }));
}
function RemoteAccess() {
    const [ssh, setSshState] = SP_REACT.useState(null);
    const [busy, setBusy] = SP_REACT.useState(false);
    const [status, setStatus] = SP_REACT.useState("");
    const [readError, setReadError] = SP_REACT.useState("");
    const busyRef = SP_REACT.useRef(false);
    busyRef.current = busy;
    const visible = useQamVisible();
    // Read once per open: nothing else flips it while the menu is up, and each read is a transient unit.
    SP_REACT.useEffect(() => {
        if (!visible)
            return;
        let cancelled = false;
        sshStatus()
            .then((next) => {
            if (cancelled || busyRef.current)
                return;
            setSshState(next);
            setReadError("");
        })
            .catch((error) => {
            if (!cancelled)
                setReadError(errorText(error));
        });
        return () => {
            cancelled = true;
        };
    }, [visible]);
    const run = async (on) => {
        if (busyRef.current)
            return;
        setBusy(true);
        setStatus("");
        try {
            setSshState(await setSsh(on));
        }
        catch (error) {
            setStatus(errorText(error));
        }
        finally {
            setBusy(false);
        }
    };
    if (ssh && !ssh.available)
        return null;
    const description = () => {
        if (!ssh)
            return readError || t("Checking…");
        if (!ssh.on)
            return t("Log in from another computer's terminal.");
        if (ssh.addresses.length === 0)
            return t("Connect to Wi-Fi to reach it.");
        return ssh.addresses.map((address) => `ssh deck@${address}`).join(t(" or "));
    };
    return (SP_JSX.jsxs(DFL.PanelSection, { title: t("REMOTE ACCESS"), children: [SP_JSX.jsx(DFL.PanelSectionRow, { children: SP_JSX.jsx(DFL.ToggleField, { label: t("Allow SSH Logins"), description: description(), checked: !!ssh?.on, disabled: busy || !ssh, onChange: (on) => {
                        if (busyRef.current)
                            return;
                        if (on)
                            DFL.showModal(SP_JSX.jsx(SshConfirmModal, { onConfirm: () => run(true) }));
                        else
                            run(false);
                    } }) }), SP_JSX.jsx(Problem, { children: status })] }));
}

// Syncthing pairing from a handheld: typing a 63-character device id with a gamepad is no fun,
// so the id is shown here for the PC side, and the PC's request shows up here to accept.
function SaveSync() {
    const [sync, setSyncState] = SP_REACT.useState(null);
    const [busy, setBusy] = SP_REACT.useState(false);
    const [status, setStatus] = SP_REACT.useState("");
    const [readError, setReadError] = SP_REACT.useState("");
    const busyRef = SP_REACT.useRef(false);
    busyRef.current = busy;
    const visible = useQamVisible();
    // Polled only while the menu is open; each poll asks Syncthing, so not too often.
    SP_REACT.useEffect(() => {
        if (!visible)
            return;
        let cancelled = false;
        const refresh = async () => {
            if (busyRef.current)
                return;
            try {
                const next = await syncStatus();
                if (cancelled || busyRef.current)
                    return;
                setSyncState(next);
                setReadError("");
            }
            catch (error) {
                if (!cancelled)
                    setReadError(errorText(error));
            }
        };
        refresh();
        const timer = window.setInterval(refresh, 10000);
        return () => {
            cancelled = true;
            window.clearInterval(timer);
        };
    }, [visible]);
    const run = async (action) => {
        if (busyRef.current)
            return;
        setBusy(true);
        setStatus("");
        try {
            setSyncState(await action());
        }
        catch (error) {
            setStatus(errorText(error));
        }
        finally {
            setBusy(false);
        }
    };
    if (sync && !sync.installed)
        return null;
    const connected = sync?.devices.filter((d) => d.connected).length ?? 0;
    const description = () => {
        if (!sync)
            return readError || t("Checking…");
        if (!sync.on)
            return t("Keeps ~/Emulation/Saves and States the same here and on your PC, with Syncthing.");
        if (!sync.running)
            return t("Starting…");
        if (!sync.devices.length)
            return t("On your PC, open Syncthing, choose Add Remote Device and pick this handheld. Then accept the PC here.");
        if (sync.devices.length === 1)
            return connected ? t("Connected to your paired device.") : t("Your paired device can't be reached right now.");
        return t("{n} of {total} paired devices connected.", { n: connected, total: sync.devices.length });
    };
    return (SP_JSX.jsxs(DFL.PanelSection, { title: t("SAVE SYNC"), children: [SP_JSX.jsx(DFL.PanelSectionRow, { children: SP_JSX.jsx(DFL.ToggleField, { label: t("Sync Emulator Saves"), description: description(), checked: !!sync?.on, disabled: busy || !sync, onChange: (on) => run(() => setSync(on)) }) }), sync?.pending.map((p) => (SP_JSX.jsx(DFL.PanelSectionRow, { children: SP_JSX.jsx(DFL.ButtonItem, { layout: "below", disabled: busy, description: t("Wants to share saves with this handheld. Its ID starts with {id}, and it's at {address}.", {
                        id: p.id.slice(0, 7),
                        address: p.address.replace(/:\d+$/, ""),
                    }), onClick: () => run(() => acceptDevice(p.id)), children: t("Accept {name}", { name: p.name }) }) }, p.id))), sync?.on && sync.deviceId ? SP_JSX.jsx(Info, { label: t("This Handheld's Device ID"), description: sync.deviceId }) : null, SP_JSX.jsx(Problem, { children: status })] }));
}

const cardSize = (card) => (card.sizeBytes ? `${(card.sizeBytes / 1e9).toFixed(0)} GB` : "");
// Tenths only matter once it's nearly full.
const freeSize = (bytes) => `${(bytes / 1e9).toFixed(bytes < 1e10 ? 1 : 0)} GB`;
const cardSpace = (card) => card.freeBytes == null ? cardSize(card) : t("{free} free of {size}", { free: freeSize(card.freeBytes), size: cardSize(card) });
function cardState(card) {
    if (card.fstype === "ext4")
        return card.mountpoint ? t("Ready for Steam games.") : t("Formatted for Steam, but not in use.");
    return card.fstype ? t("Formatted as {fstype}, which Steam can't use.", { fstype: card.fstype }) : t("Not formatted yet.");
}
function foldersState({ on, here, card, busy, note }) {
    const left = on ? card : here;
    if (busy)
        return on ? t("Moving {name}. {left} to go.", { name: busy, left }) : t("Moving {name} back to the card. {left} to go.", { name: busy, left });
    if (note === "saves")
        return t("Some saves couldn't be copied to the card. Is it full?");
    if (left && note === "room")
        return t("The handheld is too full for {left} more.", { left });
    if (left && note === "failed")
        return t("{left} couldn't be moved. They work where they are.", { left });
    if (left)
        return t("{left} to go, while no game is running.", { left });
    return on ? t("Games on the card start faster. Saves are copied to it when you close a game.") : t("They're on the card, with the games.");
}
const cardSummary = (card) => [card.label || t("no name"), cardSize(card), card.fstype].filter(Boolean).join(", ");
// closeModal must not be forwarded to ConfirmModal: its OK handler would close the dialog
// at once, and it has to stay open until the format finishes.
function FormatConfirmModal({ summary, folders, onConfirm, closeModal }) {
    const [label, setLabel] = SP_REACT.useState("SDCARD");
    const [text, setText] = SP_REACT.useState("");
    const [running, setRunning] = SP_REACT.useState(false);
    const armedRef = SP_REACT.useRef(false);
    const runningRef = SP_REACT.useRef(false);
    armedRef.current = text.trim().toLowerCase() === "format";
    runningRef.current = running;
    const start = async () => {
        if (!armedRef.current || runningRef.current)
            return;
        setRunning(true);
        await onConfirm(label);
        closeModal?.();
    };
    return (SP_JSX.jsx(DFL.ConfirmModal, { strTitle: t("Format SD Card"), strDescription: running
            ? t("Formatting. This can take a minute; don't remove the card.")
            : folders
                ? t("This erases everything on the card ({summary}), and its games' Windows folders on the handheld. Saves that aren't in Steam Cloud are lost.", { summary })
                : t("This erases everything on the card ({summary}) and formats it for Steam.", { summary }), strOKButtonText: running ? t("Formatting…") : t("Erase and Format"), bDestructiveWarning: true, bOKDisabled: !armedRef.current || running, bCancelDisabled: running, bDisableBackgroundDismiss: true, bHideCloseIcon: true, onCancel: () => {
            if (!runningRef.current)
                closeModal?.();
        }, onOK: start, children: !running ? (SP_JSX.jsxs(SP_JSX.Fragment, { children: [SP_JSX.jsx(DFL.TextField, { label: t("Name"), value: label, onChange: (event) => setLabel(event.target.value.replace(/[^A-Za-z0-9_-]/g, "").slice(0, 16)) }), SP_JSX.jsx(DFL.TextField, { label: t("Type \"format\" to confirm"), value: text, focusOnMount: true, onChange: (event) => setText(event.target.value), onKeyDown: (event) => {
                        if (event.key === "Enter")
                            start();
                    } })] })) : null }));
}
function SdCard() {
    const [card, setCard] = SP_REACT.useState(null);
    const [busy, setBusy] = SP_REACT.useState("");
    const [status, setStatus] = SP_REACT.useState("");
    const [readError, setReadError] = SP_REACT.useState("");
    const busyRef = SP_REACT.useRef(false);
    busyRef.current = busy !== "";
    const visible = useQamVisible();
    // Polled only while the menu is open; reopening refreshes at once.
    SP_REACT.useEffect(() => {
        if (!visible)
            return;
        let cancelled = false;
        const refresh = async () => {
            if (busyRef.current)
                return;
            try {
                const next = await detectSdcard();
                if (cancelled || busyRef.current)
                    return;
                setCard(next);
                setReadError("");
            }
            catch (error) {
                if (!cancelled)
                    setReadError(errorText(error));
            }
        };
        refresh();
        const timer = window.setInterval(refresh, 5000);
        return () => {
            cancelled = true;
            window.clearInterval(timer);
        };
    }, [visible]);
    const runFormat = async (label) => {
        if (busyRef.current)
            return;
        setBusy("format");
        setStatus("");
        try {
            const next = await formatSdcard(label);
            setCard(next);
        }
        catch (error) {
            setStatus(errorText(error));
        }
        finally {
            setBusy("");
        }
    };
    const keepFolders = async (on) => {
        if (busyRef.current)
            return;
        setBusy("folders");
        setStatus("");
        setCard((shown) => (shown?.folders ? { ...shown, folders: { ...shown.folders, on } } : shown));
        try {
            setCard(await setCardFolders(on));
        }
        catch (error) {
            setStatus(errorText(error));
        }
        finally {
            setBusy("");
        }
    };
    const confirmFormat = () => {
        if (!card)
            return;
        // A game that has files open on the card stops the format halfway, with the card already erased.
        const game = currentGame();
        setStatus(game ? t("Close {name} first.", { name: game.name }) : "");
        if (!game)
            DFL.showModal(SP_JSX.jsx(FormatConfirmModal, { summary: cardSummary(card), folders: !!card.folders?.here, onConfirm: runFormat }));
    };
    // Nothing to name or format without a card, or on the one Steamling is running from.
    const formattable = !!card?.present && !card.bootDisk;
    return (SP_JSX.jsxs(DFL.PanelSection, { title: t("SD CARD"), children: [formattable ? (SP_JSX.jsxs(SP_JSX.Fragment, { children: [SP_JSX.jsx(Info, { label: card.label || t("No name"), value: cardSpace(card), description: cardState(card) }), card.mountpoint && card.folders ? (SP_JSX.jsx(DFL.PanelSectionRow, { children: SP_JSX.jsx(DFL.ToggleField, { label: t("Windows Folders on the Handheld"), description: foldersState(card.folders), checked: card.folders.on, disabled: busy !== "", onChange: keepFolders }) })) : null, SP_JSX.jsx(DFL.PanelSectionRow, { children: SP_JSX.jsx(DFL.ButtonItem, { layout: "below", description: t("Erases everything on it."), disabled: busy !== "", onClick: confirmFormat, children: busy === "format" ? t("Formatting…") : t("Format SD Card") }) })] })) : (SP_JSX.jsx(Info, { label: !card
                    ? readError || t("Checking…")
                    : card.present
                        ? t("Steamling runs from this card, so it can't be formatted here.")
                        : t("No SD card in the slot") })), SP_JSX.jsx(Problem, { children: status })] }));
}

/** The cable half of the FILE TRANSFER section. */
function UsbTransfer() {
    const [usb, setUsb] = SP_REACT.useState(null);
    const [busy, setBusy] = SP_REACT.useState(false);
    const [status, setStatus] = SP_REACT.useState("");
    const [readError, setReadError] = SP_REACT.useState("");
    const busyRef = SP_REACT.useRef(false);
    busyRef.current = busy;
    const visible = useQamVisible();
    SP_REACT.useEffect(() => {
        if (!visible)
            return;
        let cancelled = false;
        usbTransferStatus()
            .then((next) => {
            if (cancelled || busyRef.current)
                return;
            setUsb(next);
            setReadError("");
        })
            .catch((error) => {
            if (!cancelled)
                setReadError(errorText(error));
        });
        return () => {
            cancelled = true;
        };
    }, [visible]);
    const run = async (on) => {
        if (busyRef.current)
            return;
        setBusy(true);
        setStatus("");
        try {
            setUsb(await setUsbTransfer(on));
        }
        catch (error) {
            setStatus(errorText(error));
        }
        finally {
            setBusy(false);
        }
    };
    if (usb && !usb.available)
        return null;
    return (SP_JSX.jsxs(SP_JSX.Fragment, { children: [SP_JSX.jsx(DFL.PanelSectionRow, { children: SP_JSX.jsx(DFL.ToggleField, { label: t("USB File Transfer"), description: !usb
                        ? readError || t("Checking…")
                        : usb.on
                            ? t("Plug into a computer and open \"Steamling\". Controllers and hubs on the port don't work until you turn this off or restart.")
                            : t("Copy files over a cable, the way a phone does."), checked: !!usb?.on, disabled: busy || !usb, onChange: (on) => run(on) }) }), SP_JSX.jsx(Problem, { children: status })] }));
}

// Getting games and files onto the handheld, and reaching it from another computer. The SD card is
// last because formatting is the only destructive action here.
function Files() {
    return (SP_JSX.jsxs(SP_JSX.Fragment, { children: [SP_JSX.jsx(AddGameSection, {}), SP_JSX.jsxs(DFL.PanelSection, { title: t("FILE TRANSFER"), children: [SP_JSX.jsx(FileSharing, {}), SP_JSX.jsx(UsbTransfer, {})] }), SP_JSX.jsx(SaveSync, {}), SP_JSX.jsx(RemoteAccess, {}), SP_JSX.jsx(SdCard, {})] }));
}

/** Puts text on the clipboard. The quick access menu has no clipboard API of its own, so this
 * selects the text in a hidden box and copies it the old way, as Decky's own settings do. */
async function copyText(text, doc = document) {
    const area = doc.createElement("textarea");
    area.value = text;
    area.setAttribute("readonly", "");
    Object.assign(area.style, { position: "fixed", top: "0", left: "0", opacity: "0" });
    const previous = doc.activeElement;
    doc.body.appendChild(area);
    area.focus();
    area.select();
    let copied = false;
    try {
        copied = doc.execCommand("copy");
    }
    catch (error) {
    }
    doc.body.removeChild(area);
    previous?.focus?.();
    if (copied)
        return true;
    try {
        await navigator.clipboard.writeText(text);
        return true;
    }
    catch (error) {
        return false;
    }
}

/** The automatic upscaler, when it applies to these settings: one is set for every game, and the
 * game has no Upscaler pick of its own. */
function automaticFor({ config, values, automatic = true }) {
    return automatic && values.upscaler === undefined ? automaticUpscaler(config.tweaks.global) : "";
}
/** Is an upscaler on for these settings, picked or automatic? */
function upscalerOn(props) {
    return Boolean(props.values.upscaler || automaticFor(props));
}
/** What Automatic does for this game: it goes by whether the game ships DLSS, FSR or XeSS, as its
 * last launch found. */
function automaticNote(suits, upscaler) {
    if (suits === "gave-up")
        return t("The game didn't get going with the {upscaler} twice, so it runs without.", { upscaler });
    if (suits === true)
        return t("This game has an upscaler NeuralScale can take over, so it gets the {upscaler}.", { upscaler });
    if (suits === false)
        return t("NeuralScale found nothing to take over in this game, so it runs without.");
    return t("The game is checked for DLSS, FSR and XeSS the next time it starts.");
}
const STATUS_MS = 2000;
/** While the game runs: what the upscaler is doing, read from the layer's status file. `expected`:
 * the settings give the game one. */
function UpscalerNow({ appid, expected }) {
    const [status, setStatus] = SP_REACT.useState(null);
    const visible = useQamVisible();
    SP_REACT.useEffect(() => {
        if (!visible)
            return;
        let cancelled = false;
        const tick = () => upscalerStatus(appid)
            .then((next) => {
            if (!cancelled)
                setStatus(next);
        })
            .catch(() => { });
        tick();
        const timer = window.setInterval(tick, STATUS_MS);
        return () => {
            cancelled = true;
            window.clearInterval(timer);
        };
    }, [appid, visible]);
    const [value, text] = !status && !expected
        ? [t("Off"), ""]
        : !status
            ? [t("Not working yet"), t("Turn on DLSS, FSR or XeSS in the game's graphics settings. If the upscaler was off when the game started, start it again.")]
            : !status.enabled
                ? [t("Off"), t("The game gets a plain stretch.")]
                : !status.active
                    ? [t("Waiting"), t("The game isn't upscaling yet.")]
                    : status.reason === "setting_up"
                        ? [t("Getting ready"), t("Until the upscaler is ready, the game gets a plain stretch.")]
                        : [
                            upscalerName(status.backend),
                            t("{render} to {output}, {ms} ms a frame", { render: status.render, output: status.output, ms: status.gpuMs }),
                        ];
    const notes = [
        text,
        status?.active ? npuNote(status.reason) || standInNote(status.backend, status.reason) : "",
        status?.launchOptions
            ? t("This game's Steam launch options picked the upscaler, so changes here wait until they're removed.")
            : "",
    ].filter(Boolean);
    return SP_JSX.jsx(Info, { label: t("Right Now"), value: value, description: notes.map((note) => SP_JSX.jsx("div", { children: note }, note)) });
}
/** Changes reach a running game straight away when it was started with the upscaler on; the
 * NPU's power setting is read when the game starts. */
function UpscalerFields(props) {
    const { config, appid, values, patch, automatic = true } = props;
    const picks = upscalerOptions(Boolean(hw(config).npuUpscaler));
    const auto = automatic ? automaticUpscaler(config.tweaks.global) : "";
    const options = auto ? [{ data: AUTOMATIC, label: t("Automatic") }, ...picks] : picks;
    const value = automaticFor(props) ? AUTOMATIC : pick(picks, values.upscaler);
    // Automatic leaves the setting out of the game's settings, which is what lets it decide.
    const change = (id) => patch({ upscaler: id === AUTOMATIC ? undefined : id });
    const suits = useSuitsAutomatic(appid, value === AUTOMATIC);
    return (SP_JSX.jsxs(SP_JSX.Fragment, { children: [SP_JSX.jsx(SelectEdit, { label: t("Upscaler"), description: value === AUTOMATIC ? [automaticNote(suits, autoName(auto)), suits === "gave-up" ? t("Pick one yourself to try again.") : ""].join(" ") : undefined, value: value, options: options, onChange: change }), value ? (SP_JSX.jsxs(SP_JSX.Fragment, { children: [SP_JSX.jsx(SelectEdit, { label: t("Sharpness"), value: pick(sharpnessOptions, values.upscalerSharpness), options: sharpnessOptions, onChange: (id) => patch({ upscalerSharpness: id }) }), isNpuBackend(value) ? (SP_JSX.jsx(SelectEdit, { label: t("NPU Power"), value: pick(powerOptions, values.upscalerPower), options: powerOptions, onChange: (id) => patch({ upscalerPower: id }) })) : null] })) : null] }));
}
function Toggle({ label, description, checked, onChange }) {
    return (SP_JSX.jsx(DFL.PanelSectionRow, { children: SP_JSX.jsx(DFL.ToggleField, { label: label, description: description, checked: checked, onChange: onChange }) }));
}
/** For a game that looks or behaves wrong upscaled. The layer reads these when the game starts. */
function FixFields(props) {
    const { config, appid, values, patch } = props;
    const vram = vramOptionsFor(hw(config).memoryMb, values.upscalerVramMb);
    return (SP_JSX.jsxs(SP_JSX.Fragment, { children: [SP_JSX.jsx(Note, { children: t("Fixes for a game that needs one. They apply the next time it starts.") }), SP_JSX.jsx(SelectEdit, { label: t("Color Fix"), description: t("Colors are washed out, too dark or too bright. HDR is for a game running in HDR."), value: pick(colorOptions, values.upscalerColor), options: colorOptions, onChange: (id) => patch({ upscalerColor: id }) }), SP_JSX.jsx(Toggle, { label: t("Force Auto Exposure"), description: t("The picture flickers, or jumps between too bright and too dark."), checked: values.upscalerAutoExposure === true, onChange: (on) => patch({ upscalerAutoExposure: on }) }), SP_JSX.jsx(Toggle, { label: t("Low-Res Motion Data"), description: t("Moving things smear or leave trails."), checked: values.upscalerNoDisplayMv === true, onChange: (on) => patch({ upscalerNoDisplayMv: on }) }), SP_JSX.jsx(SelectEdit, { label: t("Reported Video Memory"), description: t("The game won't start, or keeps its textures low, because it thinks the graphics card is too small."), value: pick(vram, values.upscalerVramMb), options: vram, onChange: (id) => patch({ upscalerVramMb: id }) }), appid === RDR2_APPID ? (SP_JSX.jsx(Toggle, { label: t("Unlock DLSS"), description: t("Patches Red Dead Redemption 2 in memory so its menu offers DLSS. Not for versions with Arxan anti-tamper."), checked: values.upscalerRdr2 === true, onChange: (on) => patch({ upscalerRdr2: on }) })) : null, SP_JSX.jsx(Toggle, { label: t("Detailed Log"), description: t("For a bug report. Saved in ~/.cache/steamling-neuralscale/logs."), checked: values.upscalerLog === true, onChange: (on) => patch({ upscalerLog: on }) })] }));
}
/** Everything at once, for the library modal. */
function NeuralScaleFields(props) {
    return (SP_JSX.jsxs(SP_JSX.Fragment, { children: [SP_JSX.jsx(UpscalerFields, { ...props }), upscalerOn(props) ? (SP_JSX.jsxs(SP_JSX.Fragment, { children: [SP_JSX.jsx(ModalHeading, { children: t("If Something Looks Wrong") }), SP_JSX.jsx(FixFields, { ...props })] })) : null] }));
}

const codeStyle = {
    fontFamily: "monospace",
    fontSize: "13px",
    lineHeight: "18px",
    wordBreak: "break-all",
    padding: "8px 10px",
    margin: "8px 0",
    borderRadius: "4px",
    background: "rgba(255, 255, 255, 0.08)",
};
/** Builds NeuralScale's settings into Steam launch options: copied to paste wherever they're
 * wanted, or put straight onto the game, keeping whatever else its launch options say. */
function LaunchOptionsModal({ config, game, initial, onChange, closeModal }) {
    const [values, setValues] = SP_REACT.useState(() => ({ ...initial }));
    const [current, setCurrent] = SP_REACT.useState(null);
    const appid = game?.appid || "";
    const name = game?.name || "";
    const onGame = current ? neuralScaleTokens(current) : [];
    const tokens = [...launchTokens(values), ...otherTokens(onGame)];
    const line = neuralScaleLine(tokens);
    const reread = () => {
        if (appid)
            getLaunchOptions(appid).then(setCurrent);
    };
    SP_REACT.useEffect(reread, [appid]);
    const copy = async (event) => {
        // The button's own window: the one that has focus, so the copy is allowed.
        const doc = event.currentTarget?.ownerDocument || document;
        const copied = await copyText(line, doc);
        toaster.toast(copied
            ? { title: t("Launch options copied"), body: t("Paste them into the game's Properties, under Launch Options.") }
            : { title: t("Couldn't copy"), body: t("Use Add to Game instead, or type the line in.") });
    };
    const put = async (next) => {
        const done = await setNeuralScaleOptions(appid, next);
        if (!done) {
            toaster.toast({ title: t("Couldn't change the launch options"), body: t("Steam didn't answer. Try again in a moment.") });
            return;
        }
        toaster.toast({
            title: next.length ? t("Added to {name}", { name }) : t("Removed from {name}", { name }),
            body: t("From the game's next launch."),
        });
        reread();
        onChange?.();
    };
    return (SP_JSX.jsxs(DFL.ModalRoot, { closeModal: closeModal, children: [SP_JSX.jsx(ModalTitle, { children: t("NeuralScale Launch Options") }), SP_JSX.jsx(Note, { children: appid
                    ? t("Pick the settings, then copy the line or add it to {name}. Launch options win over Governor's settings.", { name })
                    : t("Pick the settings, copy the line and paste it into the game's Properties, under Launch Options. Launch options win over Governor's settings.") }), SP_JSX.jsx(NeuralScaleFields, { config: { ...config, game: null }, appid: appid, values: values, patch: (patch) => setValues((old) => ({ ...old, ...patch })), automatic: false }), SP_JSX.jsx("div", { style: codeStyle, children: line }), onGame.length ? (SP_JSX.jsx(Note, { children: t("{name}'s launch options already set: {tokens}", { name, tokens: onGame.join(" ") }) })) : null, SP_JSX.jsxs(ModalButtons, { children: [SP_JSX.jsx(DFL.DialogButton, { onClick: copy, children: t("Copy") }), appid ? (SP_JSX.jsx(DFL.DialogButton, { disabled: current === null, onClick: () => put(tokens), children: t("Add to Game") })) : null, onGame.length ? (SP_JSX.jsx(DFL.DialogButton, { onClick: () => put([]), children: t("Remove from Game") })) : null, SP_JSX.jsx(DFL.DialogButton, { onClick: () => closeModal?.(), children: t("Close") })] })] }));
}

/** Which game a tab edits, and how its settings change. The This Game and NeuralScale tabs share
 * the pick (config.selectedGame), so switching game on one switches the other too. */
function useGameEditor(config, setConfig) {
    // One app-store lookup per game: worth doing once per library change, not on every render.
    const games = SP_REACT.useMemo(() => availableGames(config), [config.installedGames, config.tweaks.games]);
    const targetOptions = SP_REACT.useMemo(() => editTargetOptions(games), [games]);
    const game = config.selectedGame || config.game || null;
    const tweaks = config.tweaks;
    const gameSettings = game?.appid ? tweaks.games[game.appid] || {} : {};
    const editingDefault = !game?.appid;
    const perGameEnabled = !!(game?.appid && gameSettings.enabled === true);
    const values = editingDefault || !perGameEnabled ? tweaks.global : { ...tweaks.global, ...gameSettings };
    const patchSettings = (patch) => {
        setConfig((current) => {
            if (!current)
                return current;
            const next = { ...current, tweaks: clone(current.tweaks) };
            if (editingDefault) {
                Object.assign(next.tweaks.global, patch);
            }
            else if (perGameEnabled) {
                const existing = next.tweaks.games[game.appid] || {};
                next.tweaks.games[game.appid] = { ...existing, enabled: true, name: game.name || "", ...patch };
            }
            return next;
        });
    };
    const setPerGameEnabled = (enabled) => {
        if (!game?.appid)
            return;
        setConfig((current) => {
            if (!current)
                return current;
            const next = { ...current, tweaks: clone(current.tweaks) };
            next.tweaks.games[game.appid] = {
                ...(next.tweaks.games[game.appid] || {}),
                enabled,
                name: game.name || "",
            };
            return next;
        });
    };
    // "" is the explicit Default target, not "nothing selected"; store a sentinel
    // so it doesn't fall back to the running game in the selectedGame derivation.
    const setSelectedGame = (appid) => {
        const id = String(appid);
        if (!id) {
            setConfig((current) => (current ? { ...current, selectedGame: { appid: "", name: t("Default") } } : current));
            return;
        }
        const saved = games.find((candidate) => candidate.appid === id);
        setConfig((current) => (current ? { ...current, selectedGame: saved || null } : current));
    };
    return { games, targetOptions, game, editingDefault, perGameEnabled, values, patchSettings, setPerGameEnabled, setSelectedGame };
}

// NeuralScale, which runs an upscaler of its own when a game asks for DLSS, FSR or XeSS. Its
// settings belong to one game, so this tab edits the game the This Game tab has picked.
function NeuralScale({ config, setConfig }) {
    const { targetOptions, game, editingDefault, perGameEnabled, values, patchSettings, setPerGameEnabled, setSelectedGame } = useGameEditor(config, setConfig);
    const gameOptions = targetOptions.filter((option) => option.data !== "");
    const appid = editingDefault ? "" : game.appid;
    const editing = !!appid && perGameEnabled;
    const fields = { config, appid, values, patch: patchSettings };
    // Launch options set in Steam win over everything here, so say when the game has some. Read
    // again on every open: they can be changed in the game's Properties meanwhile.
    const visible = useQamVisible();
    const [onGame, setOnGame] = SP_REACT.useState([]);
    const [checked, setChecked] = SP_REACT.useState(0);
    SP_REACT.useEffect(() => {
        setOnGame([]);
        if (!appid || !visible)
            return;
        let live = true;
        getLaunchOptions(appid).then((current) => {
            if (live)
                setOnGame(current ? neuralScaleTokens(current) : []);
        });
        return () => {
            live = false;
        };
    }, [appid, visible, checked]);
    // Automatic belongs to every game, so it's saved with the settings for every game, whichever
    // game is picked here.
    const setAutomatic = (upscaler) => setConfig((current) => {
        if (!current)
            return current;
        const next = { ...current, tweaks: clone(current.tweaks) };
        next.tweaks.global.upscalerAuto = upscaler;
        return next;
    });
    // It starts from what the game has now: its launch options if there are any, else what the
    // settings here give it.
    const openLaunchOptions = () => DFL.showModal(SP_JSX.jsx(LaunchOptionsModal, { config: config, game: appid ? game : null, initial: onGame.length
            ? fromLaunchTokens(onGame)
            : { ...(editing ? values : {}), upscaler: values.upscaler ?? automaticUpscaler(config.tweaks.global) }, onChange: () => setChecked((n) => n + 1) }));
    // Said under the game's name, most pressing first.
    const gameNote = !appid
        ? t("Pick a game to give it its own upscaler.")
        : onGame.length
            ? t("This game's Steam launch options set NeuralScale ({tokens}), and they win over the settings here. Build Launch Options can change or remove them.", { tokens: onGame.join(" ") })
            : undefined;
    const automatic = appid ? automaticFor(fields) : "";
    const suits = useSuitsAutomatic(appid, Boolean(automatic));
    const withoutOwn = onGame.length
        ? t("Its launch options decide until you remove them.")
        : automatic
            ? `${automaticNote(suits, autoName(automatic))} ${t("Turn this on to pick one yourself.")}`
            : t("Automatic is off, so this game runs without. Turn this on to pick an upscaler for it.");
    // From what NeuralScale does, to what every game gets, to one game's own settings.
    return (SP_JSX.jsxs(SP_JSX.Fragment, { children: [SP_JSX.jsxs(DFL.PanelSection, { children: [SP_JSX.jsx(Note, { children: t("Takes over a game's DLSS, FSR or XeSS with an upscaler made for this handheld. Turn one of them on in the game's graphics settings to use it.") }), SP_JSX.jsx(SelectEdit, { label: t("Automatic"), description: t("For every game with DLSS, FSR or XeSS, unless you pick an upscaler for it below."), value: automaticUpscaler(config.tweaks.global), options: autoOptions, onChange: setAutomatic })] }), SP_JSX.jsxs(DFL.PanelSection, { title: t("ONE GAME"), children: [SP_JSX.jsx(SelectEdit, { label: t("Game"), description: gameNote, value: appid, options: gameOptions, onChange: setSelectedGame, placeholder: t("Pick a game") }), appid && config.game?.appid === appid ? (SP_JSX.jsx(UpscalerNow, { appid: appid, expected: upscalerOn(fields) && (!automatic || suits === true) })) : null, appid ? (SP_JSX.jsx(DFL.PanelSectionRow, { children: SP_JSX.jsx(DFL.ToggleField, { label: t("Use Per-Game Settings"), description: perGameEnabled ? t("This game keeps its own settings.") : withoutOwn, checked: perGameEnabled, onChange: setPerGameEnabled }) })) : null, editing ? SP_JSX.jsx(UpscalerFields, { ...fields }) : null] }), editing && upscalerOn(fields) ? (SP_JSX.jsx(DFL.PanelSection, { title: t("IF SOMETHING LOOKS WRONG"), children: SP_JSX.jsx(FixFields, { ...fields }) })) : null, SP_JSX.jsx(DFL.PanelSection, { title: t("LAUNCH OPTIONS"), children: SP_JSX.jsx(DFL.PanelSectionRow, { children: SP_JSX.jsx(DFL.ButtonItem, { layout: "below", description: appid
                            ? t("The same settings as a line in the game's Steam launch options.")
                            : t("The same settings as a line for a game's Steam launch options."), onClick: openLaunchOptions, children: t("Build Launch Options") }) }) }), SP_JSX.jsx(DFL.PanelSection, { title: t("NPU"), children: SP_JSX.jsx(Info, { label: t("FSR 4 Lite (NPU)"), value: hw(config).npuUpscaler ? t("Ready") : t("Not set up"), description: hw(config).npuUpscaler
                        ? t("For games that run on an ARM Proton. In other games it runs on the GPU.")
                        : t("Needs Qualcomm's NPU runtime. The NPU guide in Steamling's docs shows how.") }) })] }));
}

/** What each level puts on the screen, said under the list so the list itself stays short. */
const shows = {
    off: t("Nothing over the game. What you pick stays from game to game."),
    fps: t("The frame rate."),
    compact: t("One line with FPS, CPU, GPU, memory and battery."),
    detailed: t("The same readings, with clocks, temperatures and power."),
    full: t("Every reading there is."),
    custom: t("Steam's own Performance Overlay setting, until the next game starts."),
};
function PerformanceOverlay() {
    const [overlay, setOverlayState] = SP_REACT.useState(null);
    const [error, setError] = SP_REACT.useState("");
    const busy = SP_REACT.useRef(false);
    const visible = useQamVisible();
    // Re-read on every open: Steam's own Performance Overlay setting writes the same file.
    SP_REACT.useEffect(() => {
        if (!visible)
            return;
        let cancelled = false;
        overlayStatus()
            .then((next) => {
            if (!cancelled && !busy.current)
                setOverlayState(next);
        })
            .catch(() => { });
        return () => {
            cancelled = true;
        };
    }, [visible]);
    if (!overlay?.available)
        return null;
    const options = [
        { data: "off", label: t("Off") },
        { data: "fps", label: t("FPS only") },
        { data: "compact", label: t("Compact") },
        { data: "detailed", label: t("Detailed") },
        { data: "full", label: t("Everything") },
    ];
    if (overlay.level === "custom")
        options.push({ data: "custom", label: t("Set in Steam") });
    const change = async (level) => {
        if (busy.current || level === "custom")
            return;
        busy.current = true;
        setError("");
        setOverlayState({ ...overlay, level });
        try {
            setOverlayState(await setOverlay(level));
        }
        catch (err) {
            setOverlayState(overlay);
            setError(errorText(err));
        }
        finally {
            busy.current = false;
        }
    };
    return (SP_JSX.jsxs(DFL.PanelSection, { title: t("PERFORMANCE OVERLAY"), children: [SP_JSX.jsx(SelectEdit, { label: t("Show on Screen"), description: shows[overlay.level], value: overlay.level, options: options, onChange: change }), SP_JSX.jsx(Problem, { children: error })] }));
}

const REFRESH_MS = 2000;
const SHOW_KEY = "steamling-control.monitor";
function remembered() {
    try {
        return window.localStorage.getItem(SHOW_KEY) === "1";
    }
    catch (error) {
        return false;
    }
}
function remember(on) {
    try {
        window.localStorage.setItem(SHOW_KEY, on ? "1" : "0");
    }
    catch (error) {
    }
}
const dash = "–";
function cpuText(stats) {
    const clocks = stats.cpu.clusters.map((c) => `${(c.mhz / 1000).toFixed(1)}`).join(" / ");
    const load = stats.cpu.load === null ? dash : `${stats.cpu.load}%`;
    return t("{load} · {clocks} GHz", { load, clocks: clocks || dash });
}
function tempText(stats) {
    const parts = [];
    if (stats.temps.cpu !== undefined)
        parts.push(t("CPU {n}°C", { n: stats.temps.cpu }));
    if (stats.temps.gpu !== undefined)
        parts.push(t("GPU {n}°C", { n: stats.temps.gpu }));
    return parts.join(" · ") || dash;
}
function batteryText(stats) {
    const b = stats.battery;
    if (!b)
        return dash;
    const pct = b.percent === null ? dash : `${b.percent}%`;
    // Not charging (bypass charging, a charge limit) and Full both mean the charger runs the
    // handheld: the battery isn't the one being drawn from.
    if (b.status === "Not charging" || b.status === "Full")
        return `${pct} · ${t("on external power")}`;
    if (b.watts === null)
        return pct;
    const flow = b.status === "Charging" ? t("charging at {w} W", { w: b.watts }) : t("using {w} W", { w: b.watts });
    return `${pct} · ${flow}`;
}
// What the battery holds now against when new, its charge cycles and its temperature; any of them
// can be missing.
function healthText(stats) {
    const b = stats.battery;
    if (!b)
        return undefined;
    const parts = [];
    if (b.healthPct !== null)
        parts.push(t("{n}% health", { n: b.healthPct }));
    if (b.cycles !== null)
        parts.push(t("{n} charge cycles", { n: b.cycles }));
    if (b.tempC !== null)
        parts.push(t("{n}°C", { n: b.tempC }));
    return parts.join(", ") || undefined;
}
function SystemMonitor() {
    const [show, setShow] = SP_REACT.useState(remembered);
    const [stats, setStats] = SP_REACT.useState(null);
    const visible = useQamVisible();
    // Only while it is switched on and the menu is open: nothing reads these numbers otherwise.
    SP_REACT.useEffect(() => {
        if (!show || !visible)
            return;
        let cancelled = false;
        const tick = () => systemStats()
            .then((next) => {
            if (!cancelled)
                setStats(next);
        })
            .catch(() => { });
        tick();
        const timer = window.setInterval(tick, REFRESH_MS);
        return () => {
            cancelled = true;
            window.clearInterval(timer);
        };
    }, [show, visible]);
    return (SP_JSX.jsxs(DFL.PanelSection, { title: t("SYSTEM MONITOR"), children: [SP_JSX.jsx(DFL.PanelSectionRow, { children: SP_JSX.jsx(DFL.ToggleField, { label: t("Show Live Readings"), description: t("Every 2 seconds while this menu is open."), checked: show, onChange: (on) => {
                        setShow(on);
                        remember(on);
                    } }) }), show && stats ? (SP_JSX.jsxs(SP_JSX.Fragment, { children: [SP_JSX.jsx(Info, { label: t("CPU"), value: cpuText(stats) }), SP_JSX.jsx(Info, { label: t("GPU"), value: stats.gpu ? t("{mhz} of {max} MHz", { mhz: stats.gpu.mhz, max: stats.gpu.maxMhz }) : dash }), SP_JSX.jsx(Info, { label: t("Temperature"), value: tempText(stats) }), SP_JSX.jsx(Info, { label: t("Memory"), value: stats.memory
                            ? t("{used} of {total} GB", {
                                used: (stats.memory.usedMb / 1024).toFixed(1),
                                total: (stats.memory.totalMb / 1024).toFixed(1),
                            })
                            : dash }), stats.fan ? (SP_JSX.jsx(Info, { label: t("Fan"), value: stats.fan.rpm !== null ? t("{rpm} RPM", { rpm: stats.fan.rpm }) : t("{n}% speed", { n: stats.fan.percent ?? 0 }) })) : null, SP_JSX.jsx(Info, { label: t("Battery"), value: batteryText(stats), description: healthText(stats) })] })) : null] }));
}

// How hard the handheld runs, and the numbers that show whether a change helped: the overlay
// first, since it's what people reach for mid-game.
function Performance({ config, setConfig }) {
    const has = hw(config);
    const [error, setError] = SP_REACT.useState("");
    // The live, handheld-wide modes, applied at once through the backend.
    const applyMode = async (field, setter, mode) => {
        const before = config[field];
        const show = (modes) => setConfig((current) => (current ? { ...current, ...modes } : current));
        setError("");
        show({ [field]: mode });
        try {
            const { fanMode, lavdMode } = await setter(mode);
            show({ fanMode, lavdMode });
        }
        catch (err) {
            show({ [field]: before });
            setError(errorText(err));
        }
    };
    // A running game with a pick of its own is why a change here seems to do nothing.
    const own = config.game ? config.tweaks.games[config.game.appid] : undefined;
    const inUse = (field, options) => {
        const mode = own?.enabled ? options.find((option) => option.data === own[field]) : undefined;
        return mode ? t("{name} uses {mode} while it runs.", { name: config.game.name, mode: mode.label }) : undefined;
    };
    return (SP_JSX.jsxs(SP_JSX.Fragment, { children: [SP_JSX.jsx(PerformanceOverlay, {}), has.scheduler || has.fan ? (SP_JSX.jsxs(DFL.PanelSection, { title: t("CPU AND FAN"), children: [SP_JSX.jsx(Note, { children: t("For every game. A game with its own settings uses those while it runs.") }), has.scheduler ? (SP_JSX.jsx(SelectEdit, { label: t("CPU Scheduler"), description: inUse("lavdMode", lavdOptions) ?? t("Performance keeps the CPU working hard, which costs battery."), value: config.lavdMode, options: lavdOptions, onChange: (mode) => applyMode("lavdMode", setLavdMode, mode) })) : null, has.fan ? (SP_JSX.jsx(SelectEdit, { label: t("Fan Curve"), description: inUse("fanMode", fanOptions), value: config.fanMode, options: fanOptions, onChange: (mode) => applyMode("fanMode", setFanMode, mode) })) : null, SP_JSX.jsx(Problem, { children: error })] })) : null, SP_JSX.jsx(SystemMonitor, {})] }));
}

function About() {
    const [info, setInfo] = SP_REACT.useState(null);
    const [error, setError] = SP_REACT.useState("");
    const visible = useQamVisible();
    // Once per open: the bootloader check reads both ABL slots, so it is not polled.
    SP_REACT.useEffect(() => {
        if (!visible)
            return;
        let cancelled = false;
        deviceInfo()
            .then((next) => {
            if (!cancelled)
                setInfo(next);
        })
            .catch((err) => {
            if (!cancelled)
                setError(errorText(err));
        });
        return () => {
            cancelled = true;
        };
    }, [visible]);
    return (SP_JSX.jsxs(DFL.PanelSection, { title: t("ABOUT"), children: [SP_JSX.jsx(Info, { label: t("Steamling OS"), value: info?.osVersion ?? "…" }), SP_JSX.jsx(Info, { label: t("Kernel"), value: info?.kernel ?? "…" }), info?.bootloader ? SP_JSX.jsx(Info, { label: t("Bootloader"), value: info.bootloader }) : null, SP_JSX.jsx(Problem, { children: error })] }));
}

/** Game mode itself: how wide this menu is, and starting it again when it gets stuck. */
function GameMode() {
    const [error, setError] = SP_REACT.useState("");
    const confirmRestart = () => DFL.showModal(SP_JSX.jsx(DFL.ConfirmModal, { strTitle: t("Restart Game Mode"), strDescription: t("Closes Steam and any running game, then brings game mode back up. Unsaved progress in a running game is lost."), strOKButtonText: t("Restart"), onOK: () => restartGameMode().catch((err) => setError(errorText(err))) }));
    return (SP_JSX.jsxs(DFL.PanelSection, { title: t("GAME MODE"), children: [SP_JSX.jsx(MenuWidthSetting, {}), SP_JSX.jsx(DFL.PanelSectionRow, { children: SP_JSX.jsx(DFL.ButtonItem, { layout: "below", description: t("For when Steam or the screen gets stuck."), onClick: confirmRestart, children: t("Restart Game Mode") }) }), SP_JSX.jsx(Problem, { children: error })] }));
}

// Panels leave the factory a touch fast or slow, and emulators that pace to the display drift
// against their audio. steamling-panel-calibration measures the running refresh rate and trims the
// panel's frame length until it sits on the nominal rate; the result is kept across reboots.
function PanelModal({ initial, onChange, closeModal }) {
    const [status, setStatus] = SP_REACT.useState(initial);
    const [busy, setBusy] = SP_REACT.useState(initial.running);
    const [error, setError] = SP_REACT.useState("");
    const busyRef = SP_REACT.useRef(busy);
    busyRef.current = busy;
    const run = async (action) => {
        if (busyRef.current)
            return;
        setBusy(true);
        setError("");
        try {
            const next = await action();
            setStatus(next);
            onChange(next);
        }
        catch (e) {
            setError(errorText(e));
        }
        finally {
            setBusy(false);
        }
    };
    const result = status.result;
    return (SP_JSX.jsxs(DFL.ModalRoot, { closeModal: busy ? undefined : closeModal, bDisableBackgroundDismiss: busy, children: [SP_JSX.jsx(ModalTitle, { children: t("Display Refresh Calibration") }), SP_JSX.jsx("div", { children: busy
                    ? t("Measuring. This takes up to a minute; leave the device on this screen until it finishes.")
                    : `${status.saved ? t("A saved calibration is in use.") : t("Using the panel's factory timing.")} ${t("Calibrate measures the refresh rate and trims it to exactly the nominal rate, which keeps emulator audio and video in step.")}` }), result && !busy ? (SP_JSX.jsx("div", { style: { marginTop: "8px" }, children: t("{rate} Hz: measured {before} Hz, now {after} Hz.", { rate: result.rate, before: result.before.toFixed(2), after: result.after.toFixed(2) }) })) : null, SP_JSX.jsxs(ModalButtons, { children: [SP_JSX.jsx(DFL.DialogButton, { disabled: busy, onClick: () => run(panelCalibrate), children: busy ? t("Calibrating…") : t("Calibrate") }), SP_JSX.jsx(DFL.DialogButton, { disabled: busy || !status.saved, onClick: () => run(panelReset), children: t("Reset to Factory") }), SP_JSX.jsx(DFL.DialogButton, { disabled: busy, onClick: () => closeModal?.(), children: t("Close") })] }), SP_JSX.jsx(Problem, { children: error })] }));
}
/** The System tab's DISPLAY section; nothing on panels it can't trim. */
function PanelCalibration() {
    const [status, setStatus] = SP_REACT.useState(null);
    const visible = useQamVisible();
    // One cheap sysfs read per menu open; panels without the attributes never show the section.
    SP_REACT.useEffect(() => {
        if (!visible)
            return;
        let cancelled = false;
        panelStatus()
            .then((next) => { if (!cancelled)
            setStatus(next); })
            .catch(() => { });
        return () => { cancelled = true; };
    }, [visible]);
    if (!status?.available)
        return null;
    return (SP_JSX.jsx(DFL.PanelSection, { title: t("DISPLAY"), children: SP_JSX.jsx(DFL.PanelSectionRow, { children: SP_JSX.jsx(DFL.ButtonItem, { layout: "below", description: status.saved
                    ? t("The refresh rate is calibrated.")
                    : t("Trims the refresh rate so emulator sound and picture stay in step."), onClick: () => DFL.showModal(SP_JSX.jsx(PanelModal, { initial: status, onChange: setStatus })), children: t("Calibrate Display") }) }) }));
}

const SHOWN_UPDATES = 8;
// Decimal gigabytes, the unit the SD card's size and every storage label use.
const gb = (bytes) => (bytes / 1e9).toFixed(1);
// Package names as a list to read: "mesa, steamlingd and 3 more". What a snapshot has is
// "mesa steamlingd (+3 more)".
const namesOf = (targets) => {
    const [, names, more] = targets.match(/^(.*?)(?: \(\+(\d+) more\))?$/) ?? [];
    return listed((names ?? "").split(/\s+/), Number(more ?? 0));
};
const listed = (names, more) => names.join(", ") + (more > 0 ? " " + t("and {n} more", { n: more }) : "");
// Occasional upkeep: updates and rollback, the set-once screen and menu settings, and what is
// installed.
function System() {
    const [updates, setUpdates] = SP_REACT.useState(null);
    const [checking, setChecking] = SP_REACT.useState(false);
    const [status, setStatus] = SP_REACT.useState(null);
    const [snap, setSnap] = SP_REACT.useState(null);
    const [rollingBack, setRollingBack] = SP_REACT.useState(false);
    const [rollbackDone, setRollbackDone] = SP_REACT.useState(false);
    const [error, setError] = SP_REACT.useState("");
    const [rollbackError, setRollbackError] = SP_REACT.useState("");
    const busyRef = SP_REACT.useRef(false);
    const running = !!status?.running;
    busyRef.current = checking || running || rollingBack;
    const visible = useQamVisible();
    const refreshSnap = () => snapshotStatus().then(setSnap).catch(() => { });
    // Re-attach to an update that survived a QAM close (or a Steam restart), on every open.
    SP_REACT.useEffect(() => {
        if (!visible)
            return;
        let cancelled = false;
        updateStatus()
            .then((next) => {
            if (!cancelled && (next.running || next.exitCode !== null))
                setStatus(next);
        })
            .catch(() => { });
        refreshSnap();
        return () => {
            cancelled = true;
        };
    }, [visible]);
    // The update itself runs on regardless; only the progress display stops while hidden.
    SP_REACT.useEffect(() => {
        if (!running || !visible)
            return;
        const timer = window.setInterval(async () => {
            try {
                const next = await updateStatus();
                setStatus(next);
                if (!next.running) {
                    if (next.exitCode === 0)
                        setUpdates([]);
                    refreshSnap(); // a finished transaction changes snapshots + reboot-required
                }
            }
            catch (err) {
                setError(errorText(err));
            }
        }, 2000);
        return () => window.clearInterval(timer);
    }, [running, visible]);
    const check = async () => {
        if (busyRef.current)
            return;
        setChecking(true);
        setError("");
        try {
            setUpdates(await checkUpdates());
        }
        catch (err) {
            setError(errorText(err));
        }
        finally {
            setChecking(false);
        }
    };
    const start = async () => {
        if (busyRef.current)
            return;
        setError("");
        try {
            setStatus(await startUpdate());
        }
        catch (err) {
            setError(errorText(err));
        }
    };
    const confirmStart = () => DFL.showModal(SP_JSX.jsx(DFL.ConfirmModal, { strTitle: t("Install Updates"), strDescription: t("Downloads and installs all available system updates. Keep the device powered; a running game may stutter. Restart after it finishes."), strOKButtonText: t("Install"), onOK: start }));
    const lastSnapshot = snap?.supported && snap.snapshots.length > 0 ? snap.snapshots[snap.snapshots.length - 1] : null;
    // Already rolled back onto the latest snapshot: another rollback would be a no-op,
    // so hide the button until the next update (which clears the marker + snapshots anew).
    const onLastSnapshot = !!(snap?.rolledBack && lastSnapshot && snap.rolledBack.fromSnapshot === lastSnapshot.id);
    const rollBack = async () => {
        if (busyRef.current || !lastSnapshot)
            return;
        setRollbackError("");
        setRollingBack(true);
        try {
            setSnap(await startRollback(lastSnapshot.id));
            setRollbackDone(true);
        }
        catch (err) {
            setRollbackError(errorText(err));
        }
        finally {
            setRollingBack(false);
        }
    };
    const confirmRollback = () => {
        if (!lastSnapshot)
            return;
        DFL.showModal(SP_JSX.jsx(DFL.ConfirmModal, { strTitle: t("Roll Back Last Update"), strDescription: t("Restores the system to how it was before the update of {date}{targets}. Games and saves are kept. What you changed in Governor since then is undone too.", {
                date: formatDate(lastSnapshot.created),
                targets: lastSnapshot.targets ? ` (${namesOf(lastSnapshot.targets)})` : "",
            }) +
                (lastSnapshot.kernel ? " " + t("The previous kernel is restored too.") : "") +
                " " + t("Restart after it completes."), strOKButtonText: t("Roll Back"), onOK: rollBack }));
    };
    const reboot = () => rebootSystem().catch((err) => setError(errorText(err)));
    const confirmReboot = () => {
        const game = currentGame();
        if (!game)
            return reboot();
        DFL.showModal(SP_JSX.jsx(DFL.ConfirmModal, { strTitle: t("Restart Now"), strDescription: t("{name} is running. Unsaved progress in it is lost.", { name: game.name }), strOKButtonText: t("Restart"), onOK: reboot }));
    };
    const finished = !running && status?.exitCode !== null && status?.exitCode !== undefined;
    const updated = finished && status.exitCode === 0;
    const rolledBack = rollbackDone || !!snap?.rollbackPending;
    const waiting = running ? [] : updates ?? [];
    const lead = updates === null
        ? undefined
        : updates.length === 0
            ? t("Steamling is up to date.")
            : t("{n} waiting: {names}", {
                n: updates.length,
                names: listed(updates.slice(0, SHOWN_UPDATES).map((update) => update.name), updates.length - SHOWN_UPDATES),
            });
    const restartNow = (description) => (SP_JSX.jsx(DFL.PanelSectionRow, { children: SP_JSX.jsx(DFL.ButtonItem, { layout: "below", description: description, onClick: confirmReboot, children: t("Restart Now") }) }));
    return (SP_JSX.jsxs(SP_JSX.Fragment, { children: [SP_JSX.jsxs(DFL.PanelSection, { title: t("UPDATES"), children: [(updated || snap?.rebootRequired) && !running && !rolledBack ? restartNow(t("An update is installed. Restart to finish it.")) : null, rolledBack ? null : waiting.length > 0 ? (SP_JSX.jsx(DFL.PanelSectionRow, { children: SP_JSX.jsx(DFL.ButtonItem, { layout: "below", description: lead, disabled: busyRef.current, onClick: confirmStart, children: t("Install Updates") }) })) : null, rolledBack ? (SP_JSX.jsx(Info, { label: t("Waiting for a restart"), description: t("The rollback below has to finish before anything can be updated.") })) : running ? (SP_JSX.jsx(Info, { label: t("Updating…"), description: t("Safe to close this menu. Don't turn the handheld off.") })) : (SP_JSX.jsx(DFL.PanelSectionRow, { children: SP_JSX.jsx(DFL.ButtonItem, { layout: "below", description: waiting.length > 0 ? undefined : lead, disabled: busyRef.current, onClick: check, children: checking ? t("Checking…") : t("Check for Updates") }) })), finished && !updated ? SP_JSX.jsx(Problem, { children: t("The update failed (code {code}). The log says why.", { code: status.exitCode ?? "" }) }) : null, (running || (finished && !updated)) && status?.log ? (SP_JSX.jsx(Info, { label: t("Log"), description: SP_JSX.jsx("div", { className: "steamling-log", children: status.log }) })) : null, SP_JSX.jsx(Problem, { children: error })] }), snap?.supported ? (SP_JSX.jsxs(DFL.PanelSection, { title: t("ROLLBACK"), children: [rolledBack ? (restartNow(t("The system is rolled back. Restart to finish it."))) : onLastSnapshot ? (SP_JSX.jsx(Info, { label: t("Rolled Back"), description: t("The update of {date} is undone. The next one takes a new snapshot to go back to.", { date: formatDate(lastSnapshot.created) }) })) : lastSnapshot ? (SP_JSX.jsx(DFL.PanelSectionRow, { children: SP_JSX.jsx(DFL.ButtonItem, { layout: "below", description: lastSnapshot.targets
                                ? t("Undoes the update of {date}: {names}.", { date: formatDate(lastSnapshot.created), names: namesOf(lastSnapshot.targets) })
                                : t("Undoes the update of {date}.", { date: formatDate(lastSnapshot.created) }), disabled: busyRef.current, onClick: confirmRollback, children: rollingBack ? t("Rolling back…") : t("Roll Back Last Update") }) })) : (SP_JSX.jsx(Info, { label: t("No snapshots yet"), description: t("Every update takes one first.") })), snap.lowSpace ? (SP_JSX.jsx(Problem, { children: t("Only {n} GB free, so the next update may not take a snapshot.", { n: gb(snap.freeBytes) }) })) : null, SP_JSX.jsx(Problem, { children: rollbackError })] })) : null, SP_JSX.jsx(PanelCalibration, {}), SP_JSX.jsx(GameMode, {}), SP_JSX.jsx(About, {})] }));
}

function ExportNameModal({ game, base, onDone, closeModal }) {
    const [value, setValue] = SP_REACT.useState(base);
    const [busy, setBusy] = SP_REACT.useState(false);
    const overwriting = value.trim() === base;
    const submit = async () => {
        if (busy || !value.trim())
            return;
        setBusy(true);
        try {
            const result = await exportConfig(game.appid, game.name, value.trim(), true);
            onDone(result.path);
        }
        catch (error) {
            toaster.toast({ title: t("Export failed"), body: errorText(error) });
        }
        closeModal?.();
    };
    return (SP_JSX.jsx(DFL.ConfirmModal, { strTitle: t("Export Settings"), strDescription: t("{base}.steamling.json is there from an earlier export. Leave the name to replace it, or change it to keep both.", { base }), strOKButtonText: busy ? t("Exporting…") : overwriting ? t("Replace") : t("Export"), bOKDisabled: busy || !value.trim(), onCancel: () => closeModal?.(), onOK: submit, children: SP_JSX.jsx(DFL.TextField, { label: t("Name"), value: value, disabled: busy, onChange: (event) => setValue(event.target.value) }) }));
}
function ImportModal({ path, preview, game, onDone, closeModal }) {
    const profiles = preview.games;
    const [source, setSource] = SP_REACT.useState(profiles[0]?.appid || "");
    const [busy, setBusy] = SP_REACT.useState(false);
    const from = [preview.device, preview.exported && formatDate(preview.exported)].filter(Boolean).join(", ");
    const profileOptions = profiles.map((profile) => ({ data: profile.appid, label: profile.name || profile.appid }));
    const envVars = profiles.find((profile) => profile.appid === source)?.envVars;
    const submit = async () => {
        if (busy || !source)
            return;
        setBusy(true);
        try {
            const result = await applyConfig(path, source, game.appid, game.name);
            if (result.protonTool) {
                const tools = await availableCompatTools(game.appid);
                const resolved = resolveCompatTool(result.protonTool, tools);
                if (resolved.tool) {
                    setCompatTool(game.appid, resolved.tool);
                    if (resolved.fallback) {
                        toaster.toast({ title: t("Proton fallback"), body: t("{tool} isn't available, using {other}", { tool: result.protonTool, other: resolved.tool }) });
                    }
                }
                else {
                    toaster.toast({ title: t("Proton pick skipped"), body: t("{tool} isn't available here", { tool: result.protonTool }) });
                }
            }
            toaster.toast({ title: t("Settings imported"), body: game.name || game.appid });
        }
        catch (error) {
            toaster.toast({ title: t("Import failed"), body: errorText(error) });
        }
        closeModal?.();
        onDone();
    };
    return (SP_JSX.jsxs(DFL.ConfirmModal, { strTitle: t("Import Settings"), strDescription: (from ? t("Exported from {from}.", { from }) + " " : "") + t("They replace the settings {name} has now.", { name: game.name || game.appid }), strOKButtonText: busy ? t("Importing…") : t("Import"), bOKDisabled: busy || !source, onCancel: () => closeModal?.(), onOK: submit, children: [profiles.length > 1 ? (SP_JSX.jsx(SelectEdit, { label: t("Settings From"), value: source, options: profileOptions, onChange: (id) => setSource(String(id)) })) : (SP_JSX.jsx(Note, { children: t("Settings from: {name}", { name: profiles[0]?.name || profiles[0]?.appid || "" }) })), envVars ? (SP_JSX.jsx(Problem, { children: t("They set environment variables, which can make a game run commands. Import them only if you trust who made the file: {vars}", { vars: envVars }) })) : null] }));
}
/** A game's settings as a file. There's nothing to export until the game has its own (`own`);
 * importing turns them on. */
function ShareSettings({ game, own, reload }) {
    const doExport = async () => {
        try {
            const result = await exportConfig(game.appid, game.name || "", "", false);
            if (result.exists) {
                DFL.showModal(SP_JSX.jsx(ExportNameModal, { game: { appid: game.appid, name: game.name || "" }, base: result.base, onDone: (path) => toaster.toast({ title: t("Settings exported"), body: path }) }));
                return;
            }
            toaster.toast({ title: t("Settings exported"), body: result.path });
        }
        catch (error) {
            toaster.toast({ title: t("Export failed"), body: errorText(error) });
        }
    };
    const doImport = async () => {
        let path = "";
        try {
            const dir = await configDir().catch(() => "/home/deck");
            // 0 = FileSelectionType.FILE (same const-enum note as AddGame).
            const picked = await openFilePicker(0, dir, true, true);
            path = picked?.path || "";
        }
        catch (error) {
            return; // picker closed without a selection
        }
        if (!path)
            return;
        try {
            const preview = await readConfig(path);
            DFL.showModal(SP_JSX.jsx(ImportModal, { path: path, preview: preview, game: game, onDone: reload }));
        }
        catch (error) {
            toaster.toast({ title: t("Import failed"), body: errorText(error) });
        }
    };
    return (SP_JSX.jsxs(SP_JSX.Fragment, { children: [SP_JSX.jsx(Note, { children: t("This game's settings and Proton pick as a file in ~/SteamlingGameConfigs, for another handheld or a friend.") }), SP_JSX.jsx(ButtonPair, { buttons: [{ label: t("Export"), onClick: doExport, disabled: !own }, { label: t("Import"), onClick: doImport }] })] }));
}

function ShaderCache({ appid, name, running }) {
    const [info, setInfo] = SP_REACT.useState(null);
    const [busy, setBusy] = SP_REACT.useState(false);
    const [error, setError] = SP_REACT.useState("");
    const busyRef = SP_REACT.useRef(false);
    busyRef.current = busy;
    const visible = useQamVisible();
    SP_REACT.useEffect(() => {
        if (!visible || !appid)
            return;
        let cancelled = false;
        setInfo(null);
        setError("");
        cacheInfo(appid)
            .then((next) => {
            if (!cancelled)
                setInfo(next);
        })
            .catch((err) => {
            if (!cancelled)
                setError(errorText(err));
        });
        return () => {
            cancelled = true;
        };
    }, [appid, visible]);
    const clear = async () => {
        if (busyRef.current)
            return;
        setBusy(true);
        setError("");
        try {
            setInfo(await clearCache(appid));
        }
        catch (err) {
            setError(errorText(err));
        }
        finally {
            setBusy(false);
        }
    };
    const size = info ? formatBytes(info.bytes) : "…";
    const description = () => {
        if (error)
            return error;
        if (running)
            return t("Close the game to clear it.");
        if (info && info.bytes === 0)
            return t("Nothing cached yet.");
        return t("Fixes some graphics glitches after an update. The game stutters a little while it builds them again.");
    };
    return (SP_JSX.jsx(DFL.PanelSection, { title: t("SHADER CACHE"), children: SP_JSX.jsx(DFL.PanelSectionRow, { children: SP_JSX.jsx(DFL.ButtonItem, { layout: "below", description: description(), disabled: busy || running || !info || info.bytes === 0, onClick: () => DFL.showModal(SP_JSX.jsx(DFL.ConfirmModal, { strTitle: t("Clear Shader Cache"), strDescription: t("Delete the {size} of compiled shaders kept for {name}? The game builds them again as it runs.", { size, name }), strOKButtonText: t("Clear"), onOK: clear })), children: busy ? t("Clearing…") : t("Clear Shader Cache ({size})", { size }) }) }) }));
}

// A suggestion made on another handheld can name a fan or scheduler this one doesn't have.
function usable(config, settings) {
    const has = hw(config);
    const out = { ...settings };
    if (!has.fan)
        delete out.fanMode;
    if (!has.scheduler)
        delete out.lavdMode;
    if (!has.touchscreen)
        delete out.touchDisabled;
    if (!has.padSwitch)
        delete out.gamepadType;
    if (!has.upscaler || !upscalerOptions(Boolean(has.npuUpscaler)).some((o) => o.data === String(out.upscaler ?? ""))) {
        for (const key of Object.keys(out))
            if (key.startsWith("upscaler"))
                delete out[key];
    }
    if (!(config.mesaVersions || []).some((v) => v.data === out.mesaVersion))
        delete out.mesaVersion;
    return out;
}
function describe(config, suggestion) {
    const lines = [];
    const s = usable(config, suggestion.settings);
    const pick = (options, value) => options.find((o) => o.data === String(value))?.label || String(value);
    if (suggestion.proton)
        lines.push(t("Proton: {tool}", { tool: suggestion.proton }));
    if (s.lowerGraphics)
        lines.push(t("Lower Graphics: {value}", { value: pick(graphicsOptions, s.lowerGraphics) }));
    if (s.fexProfile)
        lines.push(t("FEX Preset: {value}", { value: config.fexProfiles?.[s.fexProfile]?.label || s.fexProfile }));
    if (s.audioLatency !== undefined)
        lines.push(t("Audio Buffer: {value}", { value: pick(audioLatencyOptions, s.audioLatency) }));
    if (s.mesaVersion)
        lines.push(t("Mesa Version: {value}", { value: s.mesaVersion }));
    if (s.fanMode)
        lines.push(t("Fan Curve: {value}", { value: pick(fanOptions, s.fanMode) }));
    if (s.lavdMode)
        lines.push(t("CPU Scheduler: {value}", { value: pick(lavdOptions, s.lavdMode) }));
    if (s.gamepadType)
        lines.push(t("Controller Type: {value}", { value: pick(gamepadTypeOptions(), s.gamepadType) }));
    if (s.disableXalia !== undefined)
        lines.push(s.disableXalia ? t("Xalia off") : t("Xalia on"));
    if (s.touchDisabled)
        lines.push(t("Touchscreen off while playing"));
    if (s.upscaler)
        lines.push(t("Upscaler: {value}", { value: pick(upscalerOptions(true), s.upscaler) }));
    if (s.envVars)
        lines.push(t("Environment: {value}", { value: s.envVars }));
    return lines;
}
/** One-tap known-good settings for the selected game, when the list has an entry for it. */
function Suggestion({ config, appid, apply }) {
    const suggestion = config.suggestions?.[appid];
    if (!suggestion)
        return null;
    const lines = describe(config, suggestion);
    const settings = usable(config, suggestion.settings);
    const own = config.tweaks.games[appid];
    const inUse = own?.enabled === true && Object.entries(settings).every(([key, value]) => own[key] === value);
    return (SP_JSX.jsxs(DFL.PanelSection, { title: t("SUGGESTED SETTINGS"), children: [suggestion.note ? SP_JSX.jsx(Note, { children: suggestion.note }) : null, lines.map((line) => SP_JSX.jsx(Note, { children: line }, line)), SP_JSX.jsx(DFL.PanelSectionRow, { children: SP_JSX.jsx(DFL.ButtonItem, { layout: "below", description: inUse
                        ? t("In use. You can still change anything.")
                        : suggestion.tested
                            ? t("Tested on {where}. You can still change anything afterwards.", { where: suggestion.tested })
                            : t("You can still change anything afterwards."), onClick: () => {
                        apply(settings);
                        if (suggestion.proton)
                            setCompatTool(appid, suggestion.proton);
                    }, children: t("Use Suggested Settings") }) })] }));
}

// One game's settings, or the Default every game without its own starts from. The handheld-wide
// scheduler and fan curve are on the Performance tab; a game here can override them.
function ThisGame({ config, setConfig, reload }) {
    const runtimeGame = config.game;
    const { targetOptions, game, editingDefault, perGameEnabled, values, patchSettings, setPerGameEnabled, setSelectedGame } = useGameEditor(config, setConfig);
    // A suggestion turns per-game settings on and fills them in, in one save.
    const applySuggestion = (settings) => {
        if (!game?.appid)
            return;
        setConfig((current) => {
            if (!current)
                return current;
            const next = { ...current, tweaks: clone(current.tweaks) };
            next.tweaks.games[game.appid] = {
                ...(next.tweaks.games[game.appid] || {}),
                ...settings,
                enabled: true,
                name: game.name || "",
            };
            return next;
        });
    };
    const showFields = editingDefault || perGameEnabled;
    const has = hw(config);
    const showPerf = !editingDefault && perGameEnabled && (has.fan || has.scheduler);
    // Most used first: which game, its settings, then the occasional jobs (shader cache, sharing).
    return (SP_JSX.jsxs(SP_JSX.Fragment, { children: [SP_JSX.jsxs(DFL.PanelSection, { children: [SP_JSX.jsx(SelectEdit, { label: t("Game"), description: editingDefault ? t("Default is what every game without its own settings uses.") : undefined, value: game?.appid || "", options: targetOptions, onChange: setSelectedGame }), editingDefault ? null : (SP_JSX.jsx(DFL.ToggleField, { label: t("Use Per-Game Settings"), description: perGameEnabled ? t("This game keeps its own settings.") : t("This game uses the Default settings."), checked: perGameEnabled, onChange: setPerGameEnabled }))] }), !editingDefault ? SP_JSX.jsx(Suggestion, { config: config, appid: game.appid, apply: applySuggestion }) : null, showFields ? (SP_JSX.jsxs(DFL.PanelSection, { title: t("GAME TWEAKS"), children: [SP_JSX.jsx(Note, { children: t("Changes apply the next time the game starts.") }), SP_JSX.jsx(TweakFields, { config: config, appid: editingDefault ? "" : game.appid, values: values, patch: patchSettings })] })) : null, showPerf ? (SP_JSX.jsxs(DFL.PanelSection, { title: t("PERFORMANCE"), children: [SP_JSX.jsx(Note, { children: t("Only while this game runs. Changes apply at once.") }), SP_JSX.jsx(PerfFields, { config: config, values: values, patch: patchSettings })] })) : null, !editingDefault ? (SP_JSX.jsx(ShaderCache, { appid: game.appid, name: game.name || "", running: runtimeGame?.appid === game.appid })) : null, !editingDefault ? (SP_JSX.jsx(DFL.PanelSection, { title: t("SHARE SETTINGS"), children: SP_JSX.jsx(ShareSettings, { game: { appid: game.appid, name: game.name || "" }, own: perGameEnabled, reload: reload }) })) : null] }));
}

// A loader whose API lacks the hook gets the old behaviour (always treated as open) instead of
// a crash; the choice is fixed per load, so hook order stays stable.
const useVisible = typeof useQuickAccessVisible === "function" ? useQuickAccessVisible : () => true;
function Content() {
    const [tab, setTab] = SP_REACT.useState("ThisGame");
    const [config, setConfig] = SP_REACT.useState(null);
    const [loadError, setLoadError] = SP_REACT.useState("");
    const savedTweaksSnapshot = SP_REACT.useRef("");
    const lastRunning = SP_REACT.useRef("");
    const visible = useVisible();
    const configRef = SP_REACT.useRef(config);
    configRef.current = config;
    const load = SP_REACT.useCallback(async () => {
        try {
            const next = await getConfig();
            next.game = currentGame();
            // A game that has just started is picked for you. Otherwise the pick stays, so what you
            // change after closing a game or this menu still goes to that game and not to Default.
            const running = next.game?.appid || "";
            const started = running !== "" && running !== lastRunning.current;
            lastRunning.current = running;
            const picked = configRef.current?.selectedGame;
            next.selectedGame = started ? next.game : picked?.appid && !isListed(next, picked.appid) ? null : picked;
            savedTweaksSnapshot.current = JSON.stringify(next.tweaks);
            setConfig(next);
            setLoadError("");
        }
        catch (error) {
            setLoadError(errorText(error));
        }
    }, []);
    // The settings go back to what is really saved, and it's said why. A toast, since the change can
    // have been made anywhere down the page.
    const notSaved = SP_REACT.useCallback((error) => {
        toaster.toast({ title: t("Not saved"), body: errorText(error) });
        load();
    }, [load]);
    SP_REACT.useEffect(() => {
        load();
    }, [load]);
    // Mounted once for the whole session, so re-read on every open: games installed since, and
    // edits saved from a library context-menu modal, which this copy would otherwise overwrite
    // on its next save. Skipped while an edit of our own is still waiting to be saved.
    const wasVisible = SP_REACT.useRef(visible);
    SP_REACT.useEffect(() => {
        const opened = visible && !wasVisible.current;
        wasVisible.current = visible;
        if (!opened)
            return;
        const current = configRef.current;
        if (current && JSON.stringify(current.tweaks) !== savedTweaksSnapshot.current)
            return;
        load();
    }, [visible, load]);
    // Track the running game so opening the QAM mid-game edits that game's profile: read on every
    // open, then on Steam's own start/stop notifications rather than by polling. The router may
    // update a moment after the notification, hence the short delay.
    SP_REACT.useEffect(() => {
        if (!config || !visible)
            return;
        let cancelled = false;
        const refreshRuntime = () => {
            try {
                const runtimeGame = currentGame();
                if (cancelled)
                    return;
                setConfig((current) => {
                    if (!current)
                        return current;
                    if ((current.game?.appid || "") === (runtimeGame?.appid || "") && (current.game?.name || "") === (runtimeGame?.name || ""))
                        return current;
                    return { ...current, game: runtimeGame };
                });
            }
            catch (error) {
            }
        };
        let timer;
        const unsubscribe = onGameLifetime(() => {
            window.clearTimeout(timer);
            timer = window.setTimeout(refreshRuntime, 500);
        });
        refreshRuntime();
        return () => {
            cancelled = true;
            window.clearTimeout(timer);
            unsubscribe();
        };
    }, [!!config, visible]);
    useDebouncedSave({ config, field: "tweaks", snapshot: savedTweaksSnapshot, save: saveTweaks, setConfig, onError: notSaved });
    if (!config) {
        return (SP_JSX.jsx(DFL.PanelSection, { children: loadError ? (SP_JSX.jsx(DFL.PanelSectionRow, { children: SP_JSX.jsx(DFL.ButtonItem, { layout: "below", label: t("Governor couldn't read its settings."), description: loadError, onClick: load, children: t("Try Again") }) })) : (SP_JSX.jsx(DFL.Field, { label: t("Loading…") })) }));
    }
    const tabContent = (content) => (SP_JSX.jsx("div", { className: "steamling-control-tab-content", children: content }));
    // The open tab says its name beside its icon; the others are icons only, so all six fit.
    const title = (id, name) => (SP_JSX.jsxs("div", { className: "steamling-control-tab", children: [tabIcons[id], tab === id ? SP_JSX.jsx("span", { children: name }) : null] }));
    const tabs = [
        { id: "ThisGame", title: title("ThisGame", t("This Game")), content: tabContent(SP_JSX.jsx(ThisGame, { config: config, setConfig: setConfig, reload: load })) },
        // Only on a handheld with the neuralscale package.
        ...(hw(config).upscaler
            ? [{ id: "NeuralScale", title: title("NeuralScale", t("NeuralScale")), content: tabContent(SP_JSX.jsx(NeuralScale, { config: config, setConfig: setConfig })) }]
            : []),
        { id: "Performance", title: title("Performance", t("Performance")), content: tabContent(SP_JSX.jsx(Performance, { config: config, setConfig: setConfig })) },
        { id: "Controller", title: title("Controller", t("Controller")), content: tabContent(SP_JSX.jsx(Controller, { config: config, setConfig: setConfig, reload: load })) },
        { id: "Files", title: title("Files", t("Files")), content: tabContent(SP_JSX.jsx(Files, {})) },
        { id: "System", title: title("System", t("System")), content: tabContent(SP_JSX.jsx(System, {})) },
    ];
    return (SP_JSX.jsx(QamVisible.Provider, { value: visible, children: SP_JSX.jsxs("div", { className: "steamling-control-tabs", children: [SP_JSX.jsx("style", { children: styles }), SP_JSX.jsx(MenuWidthStyle, {}), SP_JSX.jsx(DFL.Tabs, { activeTab: tab, onShowTab: setTab, tabs: tabs })] }) }));
}

/** Standalone per-game settings, opened from the library context menu. Saves on each change
 *  (no QAM debounce lifecycle here; the modal has an explicit close). */
function GameSettingsModal({ appid, name, closeModal }) {
    const [config, setConfig] = SP_REACT.useState(null);
    const [error, setError] = SP_REACT.useState("");
    // Saves go out one after another, so a slow one can't land after a newer one and undo it.
    const saving = SP_REACT.useRef(Promise.resolve());
    SP_REACT.useEffect(() => {
        getConfig()
            .then(setConfig)
            .catch((err) => setError(errorText(err)));
    }, []);
    if (!config) {
        return (SP_JSX.jsx(DFL.ModalRoot, { closeModal: closeModal, children: error ? SP_JSX.jsx(Problem, { children: t("Governor couldn't read its settings: {error}", { error }) }) : t("Loading…") }));
    }
    const gameSettings = config.tweaks.games[appid] || {};
    const enabled = gameSettings.enabled === true;
    const values = enabled ? { ...config.tweaks.global, ...gameSettings } : config.tweaks.global;
    const update = (mutate) => {
        const next = clone(config);
        mutate(next);
        setConfig(next);
        setError("");
        saving.current = saving.current
            .then(() => saveGame(appid, next.tweaks.games[appid]))
            .catch((err) => setError(errorText(err)));
    };
    const patch = (fields) => update((next) => {
        const existing = next.tweaks.games[appid] || {};
        next.tweaks.games[appid] = { ...existing, enabled: true, name, ...fields };
    });
    return (SP_JSX.jsxs(DFL.ModalRoot, { closeModal: closeModal, children: [SP_JSX.jsx(ModalTitle, { children: name || t("App {appid}", { appid }) }), SP_JSX.jsx(DFL.ToggleField, { label: t("Use Per-Game Settings"), description: enabled ? t("This game keeps its own settings.") : t("This game uses the Default settings."), checked: enabled, onChange: (on) => {
                    update((next) => {
                        next.tweaks.games[appid] = { ...(next.tweaks.games[appid] || {}), enabled: on, name };
                    });
                } }), enabled ? (SP_JSX.jsxs(SP_JSX.Fragment, { children: [SP_JSX.jsx(ModalHeading, { children: t("Game Tweaks") }), SP_JSX.jsx(Note, { children: t("Changes apply the next time the game starts.") }), SP_JSX.jsx(TweakFields, { config: config, appid: appid, values: values, patch: patch }), hw(config).fan || hw(config).scheduler ? (SP_JSX.jsxs(SP_JSX.Fragment, { children: [SP_JSX.jsx(ModalHeading, { children: t("Performance") }), SP_JSX.jsx(Note, { children: t("Only while this game runs. Changes apply at once.") })] })) : null, SP_JSX.jsx(PerfFields, { config: config, values: values, patch: patch }), hw(config).upscaler ? (SP_JSX.jsxs(SP_JSX.Fragment, { children: [SP_JSX.jsx(ModalHeading, { children: t("NeuralScale") }), SP_JSX.jsx(NeuralScaleFields, { config: config, appid: appid, values: values, patch: patch })] })) : null] })) : null, SP_JSX.jsx(ModalHeading, { children: t("Share Settings") }), SP_JSX.jsx(ShareSettings, { game: { appid, name }, own: enabled, reload: () => getConfig().then(setConfig).catch(() => { }) }), SP_JSX.jsx(Problem, { children: error ? t("Not saved: {error}", { error }) : "" })] }));
}

function isLibraryMenu(value) {
    return typeof value === "function" && !!value.prototype?.BuildManageSubmenu;
}
// The webpack UI (Decky 3) exports a component that renders the menu, not the menu's own class: it
// is reached by classname marker -> `navigator:` wrapper -> fake-render, whose element type it is.
function menuBehindItsWrapper() {
    const menuModule = DFL.findModuleChild((mod) => {
        if (typeof mod !== "object" || !mod)
            return undefined;
        for (const prop in mod) {
            try {
                if (mod[prop]?.toString?.()?.includes("().LibraryContextMenu"))
                    return mod;
            }
            catch (error) { }
        }
        return undefined;
    });
    const wrapper = menuModule && Object.values(menuModule).find((member) => {
        try {
            return typeof member === "function" && member.toString().includes("navigator:");
        }
        catch (error) {
            return false;
        }
    });
    const menu = wrapper && DFL.fakeRenderComponent(wrapper)?.type;
    return isLibraryMenu(menu) ? menu : undefined;
}
// Steam UI internals are unversioned: every step is guarded so a shape change costs the
// menu item, never the plugin.
function patchLibraryContextMenu() {
    try {
        const LibraryContextMenu = seesPrivateParts ? findSteamPart(isLibraryMenu) : menuBehindItsWrapper();
        if (!LibraryContextMenu)
            return () => { };
        // The builder returns either a plain item array or an element with children.
        const patch = DFL.afterPatch(LibraryContextMenu.prototype, "BuildManageSubmenu", function (_args, ret) {
            try {
                const overview = this.props?.overview;
                const appid = overview?.appid;
                if (!appid)
                    return ret;
                const children = Array.isArray(ret) ? ret : ret?.props?.children;
                if (!Array.isArray(children))
                    return ret;
                if (children.some((child) => child?.key === "steamling-settings"))
                    return ret;
                children.push(SP_JSX.jsx(DFL.MenuItem, { onSelected: () => DFL.showModal(SP_JSX.jsx(GameSettingsModal, { appid: String(appid), name: String(overview?.display_name ?? "") })), children: t("Governor Settings") }, "steamling-settings"));
            }
            catch (error) { }
            return ret;
        });
        return () => patch.unpatch();
    }
    catch (error) {
        return () => { };
    }
}

const HOME_CLASS = "steamling-decky-home";
function onDecky(path) {
    DFL.Navigation.Navigate(path);
    DFL.Navigation.CloseSideMenus();
}
function Row({ icon, label, onClick }) {
    return (SP_JSX.jsx(DFL.PanelSectionRow, { children: SP_JSX.jsx(DFL.ButtonItem, { layout: "below", onClick: onClick, children: SP_JSX.jsxs("div", { style: { display: "flex", alignItems: "center", justifyContent: "space-between" }, children: [icon, SP_JSX.jsx("div", { children: label })] }) }) }));
}
// Shown only on Decky's plugin list, not while a plugin's page is open.
function DeckyLinks({ state }) {
    const [listShown, setListShown] = SP_REACT.useState(!state._activePlugin);
    SP_REACT.useEffect(() => {
        const update = () => setListShown(!state._activePlugin);
        state.eventBus?.addEventListener("update", update);
        return () => state.eventBus?.removeEventListener("update", update);
    }, [state]);
    if (!listShown)
        return null;
    return (SP_JSX.jsxs(DFL.PanelSection, { children: [SP_JSX.jsx(Row, { icon: storeIcon, label: t("Decky Store"), onClick: () => onDecky("/decky/store") }), SP_JSX.jsx(Row, { icon: settingsIcon, label: t("Decky Settings"), onClick: () => onDecky("/decky/settings") })] }));
}
// The title row's two small buttons go: on the plugin list Decky's TitleView is a direct child of
// the content (a plugin's page nests it one level down, so its back button stays).
function homeCss() {
    return `.${HOME_CLASS} > .${DFL.staticClasses.Title} > :not(:first-child) { display: none !important; }`;
}
function patchDeckyChrome() {
    try {
        const hook = window.__TABS_HOOK_INSTANCE;
        const qamState = hook?.qamState;
        const tabs = Array.isArray(hook?.tabs) ? hook.tabs : qamState?.publicState?.()?.tabs;
        const tab = tabs?.find((candidate) => candidate?.id === DFL.QuickAccessTab.Decky);
        const icon = tab?.icon;
        const content = tab?.content;
        const state = content?.props?.deckyState;
        const refresh = () => {
            state?.notifyUpdate?.();
            qamState?.eventBus?.dispatchEvent?.(new Event("update"));
        };
        const iconKids = icon?.props?.children;
        if (!state || !Array.isArray(iconKids) || iconKids.length < 1 || !content?.props?.children)
            return () => { };
        if (Object.isFrozen(icon.props) || Object.isFrozen(iconKids) || Object.isFrozen(content.props))
            return () => { };
        const plug = iconKids[0];
        const panel = content.props.children;
        iconKids[0] = governorMark("1em");
        content.props.children = (SP_JSX.jsxs("div", { className: HOME_CLASS, children: [SP_JSX.jsx("style", { children: homeCss() }), panel, SP_JSX.jsx(DeckyLinks, { state: state })] }));
        refresh();
        return () => {
            iconKids[0] = plug;
            content.props.children = panel;
            refresh();
        };
    }
    catch (error) {
        return () => { };
    }
}

// Decky 4 adds its tab by swapping the function that draws the quick access menu. A menu that is on
// screen by then keeps the old one in its React node, so Decky looks that node up and swaps it there
// too. It starts from the handle on React's container, which is set once, while React keeps two
// copies of the tree and trades them with every render: the handle can lead to the older copy, from
// before the menu was there. Decky then finds nothing, and its tab stays away, with every plugin in
// it, until Steam's UI starts again. Whether that happens is down to timing, so it comes and goes
// between boots. This looks once more, from the copy that is on screen.
// The two ways Steam draws the menu, by the names in their code.
const MENUS = ["QuickAccessMenuBrowserView", "QuickAccessMenuEmbedded"];
// Steam can still be putting its pages up when Governor loads.
const LOOKS_MS = [0, 3000, 10000];
/** Puts Decky's function in the menu's node if it's missing there. True when it was. */
function repair() {
    const container = document.getElementById("root");
    const onScreen = container && DFL.getReactRoot(container)?.stateNode?.current;
    if (!onScreen)
        return false;
    let repaired = false;
    for (const name of MENUS) {
        const menu = findSteamPart((part) => typeof part?.type === "function" && String(part.type).includes(name));
        // Only where Decky did swap it: Decky 3 adds its tab another way.
        if (!menu?.type?.__deckyPatch)
            continue;
        const node = DFL.findInReactTree(onScreen, (candidate) => candidate?.elementType === menu);
        if (!node || node.type === menu.type)
            continue;
        node.type = menu.type;
        if (node.alternate)
            node.alternate.type = menu.type;
        repaired = true;
    }
    return repaired;
}
/** Steam draws the tab the next time the menu opens. Returns a function that stops looking. */
function keepDeckyTab() {
    const timers = LOOKS_MS.map((delay) => setTimeout(() => {
        try {
            if (!repair())
                return;
            console.log("[Governor] Decky's tab was missing from the quick access menu, and is back");
            window.__governorPutTabBack = true;
        }
        catch (error) {
        }
    }, delay));
    return () => timers.forEach(clearTimeout);
}

var index = definePlugin(() => {
    const stopKeepingTab = keepDeckyTab();
    const unpatchContextMenu = patchLibraryContextMenu();
    const unregisterTouch = registerTouchLifetime();
    const unregisterDownloads = registerDownloadWrapper((appid) => isGame(appid));
    const unpatchDeckyChrome = patchDeckyChrome();
    // Wider from the first time the menu opens, not only once this plugin's page has been shown.
    const stopApplying = applyWhenReady();
    getConfig()
        .then((config) => wrapAllGames(installedSteamGames(config)))
        .then(() => wrapShortcuts(nonSteamShortcuts().map((shortcut) => shortcut.appid)))
        .catch(() => { });
    return {
        name: "Governor",
        content: SP_JSX.jsx(Content, {}),
        icon: pluginIcon,
        alwaysRender: true,
        onDismount() {
            stopKeepingTab();
            unpatchContextMenu();
            unregisterTouch();
            unregisterDownloads();
            unpatchDeckyChrome();
            stopApplying();
            applyToSteamWindow(null);
        },
    };
});

export { index as default };
//# sourceMappingURL=index.js.map
