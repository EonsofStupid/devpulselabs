import {spawn} from 'node:child_process';
import {mkdir, writeFile} from 'node:fs/promises';
import {resolve} from 'node:path';
import {pathToFileURL} from 'node:url';

export async function browser() {
  const profile = resolve('target/chat-mock-review/profile-' + Date.now());
  await mkdir(profile, {recursive: true});
  const child = spawn(resolve('target/release/dptools-deps/browsers/chromium/150.0.7871.129/chrome.exe'),
    ['--headless=new', '--disable-background-networking', '--no-first-run', '--no-default-browser-check',
     '--remote-debugging-port=0', '--remote-debugging-address=127.0.0.1', '--user-data-dir='+profile, 'about:blank'],
    {windowsHide:true, stdio:['ignore','ignore','pipe']});
  let ws;
  try {
    const endpoint = await new Promise((resolveEndpoint,reject) => {
      const timer = setTimeout(()=>reject(new Error('Chromium did not expose its test endpoint')),20000);
      let output='';
      child.once('error',error=>{clearTimeout(timer);reject(error);});
      child.once('exit',code=>{clearTimeout(timer);reject(new Error('Chromium exited '+code));});
      child.stderr.on('data',data=>{
        output+=data.toString();
        const found=output.match(/DevTools listening on (ws:\/\/[^\s]+)/);
        if(found){clearTimeout(timer);resolveEndpoint(found[1]);}
      });
    });
    ws = new WebSocket(endpoint);
    await new Promise((ok,no)=>{ws.addEventListener('open',ok,{once:true});ws.addEventListener('error',no,{once:true});});
    let next=0, sessionId;
    const pending=new Map(), errors=[];
    ws.addEventListener('message',event=>{
      const msg=JSON.parse(event.data);
      if(msg.method==='Runtime.exceptionThrown') errors.push(msg.params.exceptionDetails);
      if(msg.id && pending.has(msg.id)){
        const p=pending.get(msg.id);pending.delete(msg.id);clearTimeout(p.timer);
        msg.error?p.reject(new Error(JSON.stringify(msg.error))):p.resolve(msg.result);
      }
    });
    function send(method,params={},attached=true){
      return new Promise((resolve,reject)=>{
        const id=++next;
        const timer=setTimeout(()=>{pending.delete(id);reject(new Error('Timeout '+method));},15000);
        pending.set(id,{resolve,reject,timer});
        ws.send(JSON.stringify({id,method,params,...(attached&&sessionId?{sessionId}:{})}));
      });
    }
    const target=await send('Target.createTarget',{url:'about:blank'},false);
    sessionId=(await send('Target.attachToTarget',{targetId:target.targetId,flatten:true},false)).sessionId;
    await send('Runtime.enable');await send('Page.enable');
    const evaluate=async expression=>{
      const result=await send('Runtime.evaluate',{expression,returnByValue:true,awaitPromise:true});
      if(result.exceptionDetails)throw new Error(JSON.stringify(result.exceptionDetails));
      return result.result.value;
    };
    return {send,evaluate,errors,
      async open(hash='',width=1600,height=1000){
        await send('Emulation.setDeviceMetricsOverride',{width,height,deviceScaleFactor:1,mobile:false});
        await send('Page.navigate',{url:pathToFileURL(resolve('docs/design/mocks/chat-mock.html')).href+hash});
        for(let i=0;i<100;i++){
          if(await evaluate('document.readyState')==='complete')break;
          await new Promise(ok=>setTimeout(ok,30));
        }
        await evaluate('document.fonts.ready.then(()=>true)');
      },
      async shot(name){
        const shot=await send('Page.captureScreenshot',{format:'png',captureBeyondViewport:false});
        await writeFile(resolve(name),Buffer.from(shot.data,'base64'));
      },
      async close(){try{await send('Browser.close',{},false);}catch{}ws.close();child.kill();}
    };
  } catch(error) {ws?.close();child.kill();throw error;}
}
