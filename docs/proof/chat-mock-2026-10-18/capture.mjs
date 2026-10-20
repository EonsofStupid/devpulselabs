import {browser} from './browser.mjs';
import {mkdir,writeFile} from 'node:fs/promises';
const b=await browser();
const report=[];
try {
  await mkdir('docs/proof/chat-mock-2026-10-18',{recursive:true});
  for(const [width,height] of [[1100,700],[1600,1000]]) {
    for(const stage of ['ready','connect','handoff','providers','approval']){
      await b.open('#'+stage,width,height);
      const info=await b.evaluate(`JSON.stringify({stage:state.stage,modal:state.modal,title:document.title,width:innerWidth,height:innerHeight,overflow:document.documentElement.scrollWidth>innerWidth,controls:[...document.querySelectorAll('button,input,textarea,select,summary')].filter(x=>x.getBoundingClientRect().width>0).map(x=>({label:x.textContent.trim().slice(0,50),title:!!x.title,width:x.getBoundingClientRect().width,height:x.getBoundingClientRect().height})),fonts:[document.fonts.check('16px "Space Grotesk"'),document.fonts.check('16px "JetBrains Mono"')]})`);
      report.push(JSON.parse(info));
      await b.shot(`docs/proof/chat-mock-2026-10-18/${stage}-${width}x${height}.png`);
    }
  }
  await writeFile('target/chat-mock-review/layout.json',JSON.stringify({report,errors:b.errors},null,2));
  console.log(JSON.stringify({captures:report.length,overflow:report.filter(x=>x.overflow),missingTooltips:report.flatMap(x=>x.controls.filter(c=>!c.title)),shortControls:report.flatMap(x=>x.controls.filter(c=>c.height<63)),errors:b.errors}));
}finally{await b.close();}
