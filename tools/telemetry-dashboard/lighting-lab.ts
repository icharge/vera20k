/**
 * VERA's lighting lab in the offline debug tools: the map's [Lighting] values
 * live, presets, and the shader with its dynamic lights. Presentation only;
 * the engine clamps every value and the simulation never sees them.
 */
import { LightingLabReport } from "./types.js";

type LabLighting = { ambient: number; red: number; green: number; blue: number; ground: number; level: number };
type Shader = "classic" | "enhanced";
type DynamicLights = {
  shader: Shader; headlights: number; glow: number; strength: number;
  shadows: number; sun: number; shadow_length: number;
};
export type LightingCommand =
  | { cmd: "set_lighting"; lighting: LabLighting | null }
  | { cmd: "set_dynamic_lights"; lights: DynamicLights };

/** [Lighting] keys in the report's order, with their slider ranges. */
const KEYS: { key: keyof LabLighting; label: string; min: number; max: number; scale: number }[] = [
  { key: "ambient", label: "Ambient", min: 0, max: 200, scale: 100 },
  { key: "red", label: "Red", min: 0, max: 200, scale: 100 },
  { key: "green", label: "Green", min: 0, max: 200, scale: 100 },
  { key: "blue", label: "Blue", min: 0, max: 200, scale: 100 },
  { key: "ground", label: "Ground", min: -200, max: 200, scale: 1000 },
  { key: "level", label: "Level", min: -100, max: 100, scale: 1000 },
];

/** Presets over the map's own Ground and Level. */
const PRESETS: { name: string; values: Partial<LabLighting> | null }[] = [
  { name: "Map default", values: null },
  { name: "Midday", values: { ambient: 100, red: 100, green: 100, blue: 100 } },
  { name: "Sunset", values: { ambient: 80, red: 115, green: 88, blue: 70 } },
  { name: "Moonlit night", values: { ambient: 45, red: 55, green: 70, blue: 115 } },
  { name: "Pitch black", values: { ambient: 20, red: 60, green: 65, blue: 90 } },
];

let report: LightingLabReport | null = null;
let send: ((command: LightingCommand) => void) | null = null;
let pending: number | null = null;
let pendingLights: number | null = null;

function el<T extends HTMLElement>(id: string): T {
  return document.getElementById(id) as T;
}

function sliders(): LabLighting {
  const values = {} as LabLighting;
  for (const spec of KEYS) values[spec.key] = Number(el<HTMLInputElement>(`lab-${spec.key}`).value);
  return values;
}

function lights(): DynamicLights {
  return {
    shader: el<HTMLSelectElement>("lab-shader").value as Shader,
    headlights: Number(el<HTMLInputElement>("lab-headlights").value),
    glow: Number(el<HTMLInputElement>("lab-glow").value),
    strength: Number(el<HTMLInputElement>("lab-strength").value),
    shadows: Number(el<HTMLInputElement>("lab-shadows").value),
    sun: Number(el<HTMLInputElement>("lab-sun").value),
    shadow_length: Number(el<HTMLInputElement>("lab-shadow-length").value),
  };
}

function label(spec: (typeof KEYS)[number], value: number): string {
  return `${spec.label} ${(value / spec.scale).toFixed(spec.scale === 100 ? 2 : 3)}`;
}

/** A slider drag sends its last value 150 ms after it stops moving: the
 *  server closes a session that sends more than 16 commands a second. */
function sendLighting(values: LabLighting | null): void {
  if (pending !== null) window.clearTimeout(pending);
  pending = window.setTimeout(() => {
    pending = null;
    send?.({ cmd: "set_lighting", lighting: values });
  }, 150);
}

function sendLights(): void {
  if (pendingLights !== null) window.clearTimeout(pendingLights);
  pendingLights = window.setTimeout(() => {
    pendingLights = null;
    send?.({ cmd: "set_dynamic_lights", lights: lights() });
  }, 150);
}

function build(): void {
  const rows = el<HTMLDivElement>("lab-sliders");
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
  const presets = el<HTMLDivElement>("lab-presets");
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
      sendLighting({ ...sliders(), ground, level, ...preset.values } as LabLighting);
    });
    presets.append(button);
  }
  for (const id of ["lab-shader", "lab-headlights", "lab-glow", "lab-strength", "lab-shadows", "lab-sun", "lab-shadow-length"]) {
    el<HTMLElement>(id).addEventListener("input", sendLights);
  }
}

/** Echo the engine's values, leaving a control the user is holding alone. */
function sync(): void {
  const fields = el<HTMLFieldSetElement>("lab-fields");
  fields.disabled = !report || !send;
  if (!report) return;
  const values = report.lab ?? report.map;
  KEYS.forEach((spec, index) => {
    const slider = el<HTMLInputElement>(`lab-${spec.key}`);
    if (document.activeElement !== slider && pending === null) slider.value = String(values[index]);
    el<HTMLSpanElement>(`lab-${spec.key}-label`).textContent = label(spec, Number(slider.value));
  });
  el<HTMLParagraphElement>("lab-source").textContent = report.lab
    ? "Lab values (the map is unchanged; Map default puts it back)"
    : "The map's own [Lighting]";
  const held = (id: string): boolean => document.activeElement === el(id) || pendingLights !== null;
  if (!held("lab-shader")) el<HTMLSelectElement>("lab-shader").value = report.shader;
  if (!held("lab-headlights")) el<HTMLInputElement>("lab-headlights").value = String(report.headlights);
  if (!held("lab-glow")) el<HTMLInputElement>("lab-glow").value = String(report.glow);
  if (!held("lab-strength")) el<HTMLInputElement>("lab-strength").value = String(report.strength);
  if (!held("lab-shadows")) el<HTMLInputElement>("lab-shadows").value = String(report.shadows);
  if (!held("lab-sun")) el<HTMLInputElement>("lab-sun").value = String(report.sun);
  if (!held("lab-shadow-length")) el<HTMLInputElement>("lab-shadow-length").value = String(report.shadow_length);
}

export function setupLightingLab(sender: (command: LightingCommand) => void): void {
  send = sender;
  build();
  sync();
}

export function updateLightingLab(next: LightingLabReport | null, enabled: boolean): void {
  report = enabled ? next : null;
  sync();
}
