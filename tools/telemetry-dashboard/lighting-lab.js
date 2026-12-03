/** [Lighting] keys in the report's order, with their slider ranges. */
const KEYS = [
    { key: "ambient", label: "Ambient", min: 0, max: 200, scale: 100 },
    { key: "red", label: "Red", min: 0, max: 200, scale: 100 },
    { key: "green", label: "Green", min: 0, max: 200, scale: 100 },
    { key: "blue", label: "Blue", min: 0, max: 200, scale: 100 },
    { key: "ground", label: "Ground", min: -200, max: 200, scale: 1000 },
    { key: "level", label: "Level", min: -100, max: 100, scale: 1000 },
];
/** Presets over the map's own Ground and Level. */
const PRESETS = [
    { name: "Map default", values: null },
    { name: "Midday", values: { ambient: 100, red: 100, green: 100, blue: 100 } },
    { name: "Sunset", values: { ambient: 80, red: 115, green: 88, blue: 70 } },
    { name: "Moonlit night", values: { ambient: 45, red: 55, green: 70, blue: 115 } },
    { name: "Pitch black", values: { ambient: 20, red: 60, green: 65, blue: 90 } },
];
let report = null;
let send = null;
let pending = null;
let pendingLights = null;
function el(id) {
    return document.getElementById(id);
}
function sliders() {
    const values = {};
    for (const spec of KEYS)
        values[spec.key] = Number(el(`lab-${spec.key}`).value);
    return values;
}
function lights() {
    return {
        shader: el("lab-shader").value,
        headlights: Number(el("lab-headlights").value),
        glow: Number(el("lab-glow").value),
        strength: Number(el("lab-strength").value),
        shadows: Number(el("lab-shadows").value),
        sun: Number(el("lab-sun").value),
        shadow_length: Number(el("lab-shadow-length").value),
    };
}
function label(spec, value) {
    return `${spec.label} ${(value / spec.scale).toFixed(spec.scale === 100 ? 2 : 3)}`;
}
/** A slider drag sends its last value 150 ms after it stops moving: the
 *  server closes a session that sends more than 16 commands a second. */
function sendLighting(values) {
    if (pending !== null)
        window.clearTimeout(pending);
    pending = window.setTimeout(() => {
        pending = null;
        send?.({ cmd: "set_lighting", lighting: values });
    }, 150);
}
function sendLights() {
    if (pendingLights !== null)
        window.clearTimeout(pendingLights);
    pendingLights = window.setTimeout(() => {
        pendingLights = null;
        send?.({ cmd: "set_dynamic_lights", lights: lights() });
    }, 150);
}
function build() {
    const rows = el("lab-sliders");
    for (const spec of KEYS) {
        const row = document.createElement("label");
        row.className = "cheat-row";
        const name = document.createElement("span");
        name.className = "cheat-label";
        name.id = `lab-${spec.key}-label`;
        const slider = document.createElement("input");
        slider.type = "range";
        slider.id = `lab-${spec.key}`;
        slider.min = String(spec.min);
        slider.max = String(spec.max);
        slider.addEventListener("input", () => {
            name.textContent = label(spec, Number(slider.value));
            sendLighting(sliders());
        });
        row.append(name, slider);
        rows.append(row);
    }
    const presets = el("lab-presets");
    for (const preset of PRESETS) {
        const button = document.createElement("button");
        button.type = "button";
        button.className = "cheat-chip";
        button.textContent = preset.name;
        button.addEventListener("click", () => {
            if (!preset.values || !report) {
                sendLighting(null);
                return;
            }
            const [, , , , ground, level] = report.map;
            sendLighting({ ...sliders(), ground, level, ...preset.values });
        });
        presets.append(button);
    }
    for (const id of ["lab-shader", "lab-headlights", "lab-glow", "lab-strength", "lab-shadows", "lab-sun", "lab-shadow-length"]) {
        el(id).addEventListener("input", sendLights);
    }
}
/** Echo the engine's values, leaving a control the user is holding alone. */
function sync() {
    const fields = el("lab-fields");
    fields.disabled = !report || !send;
    if (!report)
        return;
    const values = report.lab ?? report.map;
    KEYS.forEach((spec, index) => {
        const slider = el(`lab-${spec.key}`);
        if (document.activeElement !== slider && pending === null)
            slider.value = String(values[index]);
        el(`lab-${spec.key}-label`).textContent = label(spec, Number(slider.value));
    });
    el("lab-source").textContent = report.lab
        ? "Lab values (the map is unchanged; Map default puts it back)"
        : "The map's own [Lighting]";
    const held = (id) => document.activeElement === el(id) || pendingLights !== null;
    if (!held("lab-shader"))
        el("lab-shader").value = report.shader;
    if (!held("lab-headlights"))
        el("lab-headlights").value = String(report.headlights);
    if (!held("lab-glow"))
        el("lab-glow").value = String(report.glow);
    if (!held("lab-strength"))
        el("lab-strength").value = String(report.strength);
    if (!held("lab-shadows"))
        el("lab-shadows").value = String(report.shadows);
    if (!held("lab-sun"))
        el("lab-sun").value = String(report.sun);
    if (!held("lab-shadow-length"))
        el("lab-shadow-length").value = String(report.shadow_length);
}
export function setupLightingLab(sender) {
    send = sender;
    build();
    sync();
}
export function updateLightingLab(next, enabled) {
    report = enabled ? next : null;
    sync();
}
