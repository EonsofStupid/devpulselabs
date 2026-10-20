// Docs-only C1 design preview. No dependencies; authored ColdLight data only.
import { readFileSync, writeFileSync, existsSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, resolve } from 'node:path';
import { Script } from 'node:vm';
const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, '../../..');
const read = name => JSON.parse(readFileSync(resolve(root, 'crates/coldlight/tokens', name + '.json'), 'utf8'));
const H = read('hues'), T = read('traits'), F = read('fonts'), fluid = read('fluid'), motion = read('motion');
const hues = Object.fromEntries(Object.values(H.groups).flatMap(g => g.hues || []).filter(h => 'hue' in h).map(h => [h.id, {hue:h.hue,chroma:h.chroma,curve:h.curve || 'brand',chromaCurve:h.chromaCurve || 'linear-to-500'}]));
const required = {hues:['cyan','violet','teal','viridian','amber','coral'],traits:['neubrutalist','claymorphic','cyber'],fonts:['spacegrotesk','jetbrainsmono']};
for (const id of required.hues) if (!hues[id]) throw Error('REFUSED: missing hue ' + id);
for (const id of required.traits) if (!T.traits.some(t => t.id === id)) throw Error('REFUSED: missing trait ' + id);
for (const id of required.fonts) {
  const font = F.fonts.find(f => f.id === id);
  if (!font || !existsSync(resolve(root, 'crates/coldlight/assets/fonts', font.file))) throw Error('REFUSED: missing font ' + id);
}
const validateRefs = value => {
  if (!value || typeof value !== 'object') return;
  if (value.hue && !hues[value.hue]) throw Error('REFUSED: unknown trait hue ' + value.hue);
  for (const child of Object.values(value)) validateRefs(child);
};
T.traits.forEach(validateRefs);
const data = {hues,traits:T.traits,fonts:F.fonts,fluid:fluid.groups,motion,required};
const fonts = required.fonts.map(id => {const f=F.fonts.find(f=>f.id===id);return `@font-face{font-family:"${f.label}";src:url("../../../crates/coldlight/assets/fonts/${f.file}") format("truetype");font-weight:100 900;font-display:swap}`;}).join('\n');
const engine = readFileSync(resolve(here,'_coldlight-engine.js'),'utf8').split('\n').slice(3).join('\n');
const template = readFileSync(resolve(here,'_chat-mock.tpl.html'),'utf8');
for (const marker of ['/*__DATA__*/null','/*__ENGINE__*/','/*__FONTS__*/']) if (!template.includes(marker)) throw Error('REFUSED: missing template slot ' + marker);
const output = template.replace('/*__DATA__*/null',JSON.stringify(data).replaceAll('<','\\u003c')).replace('/*__ENGINE__*/',engine).replace('/*__FONTS__*/',fonts);
for (const [,script] of output.matchAll(/<script>([\s\S]*?)<\/script>/g)) new Script(script,{filename:'chat-mock.html'});
writeFileSync(resolve(here,'chat-mock.html'),output.replaceAll('\r\n','\n'),'utf8');
console.log('Generated chat-mock.html; authored hue/trait/font references and script syntax validated.');
console.log('Review caveat: clay blur metadata is rendered as zero-blur scatter; no authored token was changed.');
