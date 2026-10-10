/* GENERATED-INTO-MOCKS — the ONE mirror of crates/coldlight/build.rs (OKLCH ladders)
   + cl::surface / cl::ink (crates/coldlight/src/lib.rs). Inlined by each mock generator
   at /*__ENGINE__*/. Expects a global `D` with `D.hues` before it. Edit HERE only. */
/* ── the ColdLight OKLCH engine, mirrored from build.rs ── */
const STEPS=[25,50,100,200,300,400,500,600,700,800,900,950,975],FLOOR=.10;
const LC={brand:[.99,.98,.95,.90,.84,.79,.72,.62,.52,.42,.32,.22,.14],
          luminous:[.99,.97,.94,.90,.86,.82,.78,.72,.60,.46,.34,.24,.15],
          utility:[.98,.96,.92,.86,.79,.72,.65,.56,.47,.38,.29,.21,.14],
          surface:[.97,.94,.89,.82,.74,.66,.58,.49,.40,.31,.23,.16,.11]};
const CC={"linear-to-500":[.08,.15,.30,.55,.80,.95,1,1,.90,.75,.55,.35,.22],
          bloom:[.45,.60,.75,.88,.96,1,.98,.88,.72,.55,.38,.24,.14],
          flat:[1,1,1,1,1,1,1,1,1,1,1,1,1]};
function ramp(id,s){const h=D.hues[id],i=STEPS.indexOf(s);
  const L=(LC[h.curve]||LC.brand)[i], C=h.chroma*((CC[h.chromaCurve]||CC["linear-to-500"])[i]);
  return `oklch(${Math.max(L,FLOOR).toFixed(3)} ${C.toFixed(4)} ${h.hue})`;}
const mix=(c,a)=>a>=.999?c:`color-mix(in oklab, ${c} ${(a*100).toFixed(1)}%, transparent)`;
const SURF={WELL:"#07090e",BASE:"#0a0c12",RAISED:"#11141d",OVERLAY:"#181c27",HAIRLINE:"#232836"};
const INK={STRONG:"#eef2f9",BASE:"#c2c9d6",MUTED:"#8a93a6",SUBTLE:"#5b6478"};
const FONTS={spacegrotesk:'"Space Grotesk",system-ui,sans-serif', michroma:'"Michroma",system-ui,sans-serif',
  rajdhani:'"Rajdhani",system-ui,sans-serif', exo2:'"Exo 2",system-ui,sans-serif',
  chakrapetch:'"Chakra Petch",system-ui,sans-serif', oxanium:'"Oxanium",system-ui,sans-serif'};

function ref(r,tone){ if(!r) return null;
  if(r.black) return "#000000";
  if(r.surface) return SURF[r.surface];
  if(r.ink) return INK[r.ink];
  if(r.hue) return ramp(r.hue, r.step);
  if(r.tone!==undefined) return ramp(tone, r.tone);
  return null; }
const alpha=r=>(r&&r.alpha!==undefined)?r.alpha/255:1;
const by=(arr,id)=>arr.find(x=>x.id===id);

/* A back-glow is NOT a blur. It is concentric hard rings at falling alpha —
   exactly what the egui painter draws, and why this reads soft under a
   no-blur doctrine. Smallest first: in CSS the first shadow paints on top. */
const FALL=[1,.55,.3,.15];
