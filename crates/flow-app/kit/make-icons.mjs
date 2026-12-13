// Makes icons.js from the pictures FlowAgent itself uses, so apps match it.
//
//   node crates/flow-app/kit/make-icons.mjs
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const source = fs.readFileSync(path.join(here, "../../../app/src/ui/icons.tsx"), "utf8");

const ATTRIBUTES = {
  strokeLinecap: "stroke-linecap",
  strokeLinejoin: "stroke-linejoin",
  strokeWidth: "stroke-width",
  strokeMiterlimit: "stroke-miterlimit",
  strokeDasharray: "stroke-dasharray",
  strokeOpacity: "stroke-opacity",
  fillRule: "fill-rule",
  fillOpacity: "fill-opacity",
  clipRule: "clip-rule",
};

const drawings = {};
for (const [, name, jsx] of source.matchAll(/^export const (\w+) = icon\((.*)\);\r?$/gm)) {
  if (/[{}]/.test(jsx)) throw new Error(`${name} has code in its drawing`);
  let svg = jsx.replace(/^<>|<\/>$/g, "");
  for (const [from, to] of Object.entries(ATTRIBUTES)) svg = svg.replaceAll(`${from}=`, `${to}=`);
  if (/\s[a-z]+[A-Z][A-Za-z]*=/.test(svg.replaceAll("viewBox=", ""))) {
    throw new Error(`${name} has an attribute this script does not know`);
  }
  drawings[name] = svg;
}
const aliases = {};
for (const [, name, of] of source.matchAll(/^export const (\w+) = (\w+);\r?$/gm)) aliases[name] = of;
if (Object.keys(drawings).length < 100) throw new Error("the pictures were not found");

const code = `// Made by make-icons.mjs; do not edit. Pictures: the Solar set by 480 Design,
// CC BY 4.0, changed to fit FlowAgent.
import { html } from "/kit/preact.js";

const drawings = ${JSON.stringify(drawings, null, 1)};
for (const [name, of] of Object.entries(${JSON.stringify(aliases)})) drawings[name] = drawings[of];

/** Every name \`Icon\` knows. */
export const iconNames = Object.keys(drawings).sort();

/** \`html\\\`<\${Icon} name="Plus" />\\\`\`. Give a label only when the picture stands alone. */
export function Icon({ name, size = 18, label, ...rest }) {
  return html\`<svg
    viewBox="0 0 24 24"
    width=\${size}
    height=\${size}
    fill="none"
    stroke-width="1.5"
    aria-hidden=\${label ? undefined : "true"}
    aria-label=\${label}
    role=\${label ? "img" : undefined}
    ...\${rest}
    dangerouslySetInnerHTML=\${{ __html: drawings[name] ?? "" }}
  />\`;
}
`;
fs.writeFileSync(path.join(here, "icons.js"), code);
console.log(`${Object.keys(drawings).length} pictures, ${Object.keys(aliases).length} other names`);
