const {chromium}=require('playwright');
const [,, url, out] = process.argv;
(async()=>{const b=await chromium.launch();
const p=await b.newPage({viewport:{width:1440,height:900},deviceScaleFactor:1,locale:'ar'});
p.on('pageerror',e=>console.log('ERR',e.message.slice(0,200)));
await p.goto(url,{waitUntil:'networkidle'});await p.addStyleTag({content:'*,*::before,*::after{animation:none!important;transition:none!important}'});await p.waitForTimeout(800);
await p.screenshot({path:out});await b.close();})();
