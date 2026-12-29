// Walks through the whole window in a real browser, once.
//   PLAYWRIGHT=path/to/node_modules/playwright UNIFORM_MAKER=path/to/program node tests/window.mjs [GAME]
// VIEW=1280x720, LOOK=dark and BROWSER=firefox try another window. Without GAME: the invented game. SHOTS=folder saves pictures: with a real game they contain game art, so keep them out of the repository.
import assert from "node:assert/strict";
import {spawn} from "node:child_process";
import {createRequire} from "node:module";
import {chmodSync,cpSync,existsSync,mkdirSync,mkdtempSync,readFileSync,readdirSync,renameSync,rmSync,writeFileSync} from "node:fs";
import {tmpdir} from "node:os";
import {join,resolve,delimiter} from "node:path";
import {crc32,deflateSync} from "node:zlib";

const {PLAYWRIGHT,UNIFORM_MAKER,SHOTS,VIEW="1440x900",LOOK="light",BROWSER="chromium",BROWSER_ARGS="--use-angle=vulkan --enable-features=Vulkan"}=process.env;
const browsers=createRequire(import.meta.url)(resolve(PLAYWRIGHT)),chrome=BROWSER==="chromium",[width,height]=VIEW.split("x").map(Number),real=process.argv[2],game=real ? resolve(real) : "invented game";
const work=mkdtempSync(join(tmpdir(),"uniform-window-")),home=join(work,"home"),folder=n=>{const f=join(work,n);mkdirSync(f,{recursive:true});return f;};

function png(w,h,color) {
  const raw=Buffer.alloc(h*(w*4+1));
  for (let y=0;y<h;y++) for (let x=0;x<w;x++) raw.set(color(x,y),y*(w*4+1)+1+x*4);
  const part=(t,d)=>{const b=Buffer.concat([Buffer.from(t),d]),o=Buffer.alloc(b.length+8);o.writeUInt32BE(d.length);b.copy(o,4);o.writeUInt32BE(crc32(b),b.length+4);return o;};
  const head=Buffer.alloc(13);head.writeUInt32BE(w);head.writeUInt32BE(h,4);head.set([8,6,0,0,0],8);
  return Buffer.concat([Buffer.from("\x89PNG\r\n\x1a\n","latin1"),part("IHDR",head),part("IDAT",deflateSync(raw)),part("IEND",Buffer.alloc(0))]);
}
const stripes=(a,b,n=512)=>png(n,n,(x,y)=>[...(x%64<16 ? a : b),255]);

// Opening folders and pages must not open anything on this computer.
const bin=folder("bin"),opened=join(work,"opened");
for (const n of ["xdg-open","open","explorer"]) {writeFileSync(join(bin,n),`#!/bin/sh\necho "$1" >> "${opened}"\n`);chmodSync(join(bin,n),0o755);}
const documents=folder("person/Documents");folder("person/Desktop");
const env={...process.env,HOME:join(work,"person"),PATH:bin+delimiter+process.env.PATH};
const app=spawn(resolve(UNIFORM_MAKER),["--stay","--no-open","--home",home,...(real ? [] : ["--invented"])],{env,stdio:["ignore","pipe","inherit"]});
const url=await new Promise(ok=>app.stdout.on("data",d=>{const m=/http\S+/.exec(d);if (m) ok(m[0]);}));
const browser=await browsers[BROWSER].launch(chrome ? {args:BROWSER_ARGS.split(" ")} : {}),page=await browser.newPage({viewport:{width,height},colorScheme:LOOK,acceptDownloads:true});
const wrong=[],times={};
page.on("pageerror",e=>wrong.push(e.stack));page.on("console",m=>m.type()==="error" && wrong.push(m.text()));
page.on("request",r=>{if (!/^(http:\/\/127\.0\.0\.1:|data:|blob:)/.test(r.url())) wrong.push("left this computer: "+r.url());});
/** A picture, after everything that opens has opened. Whatever can be pressed must be large enough. */
const shot=async n=>{
  await page.mouse.move(1,1);await page.waitForTimeout(260);if (SHOTS) await page.screenshot({path:join(SHOTS,n+".png")});
  const small=await page.evaluate(()=>[...document.querySelectorAll("button,summary,input,select,[role=tab]")].filter(e=>e.checkVisibility() && !e.closest(".code details")).map(e=>[(e.closest("label") ?? e).getBoundingClientRect(),e]).filter(([r])=>r.height<31.5 || r.width<31.5).map(([r,e])=>`${e.id || e.textContent || e.type} ${r.width}x${r.height}`));
  assert.deepEqual(small,[],"too small to press");
};
const state=()=>page.evaluate(()=>window.uniformMaker.state),until=(f,a)=>page.waitForFunction(f,a,{timeout:+(process.env.WAIT ?? 180000)});
const drawn=()=>until(()=>{const m=window.uniformMaker;return m.wall.stamps===m.state.stamps && m.wall.cards.every(c=>m.wall.good(c));});
const look=id=>page.evaluate(id=>{const c=window.uniformMaker.wall.cards[id].pics[0],d=c.getContext("2d").getImageData(0,0,c.width,c.height).data;let n=0,s=[0,0,0];for (let i=0;i<d.length;i+=4) if (d[i+3]) {n++;for (let k=0;k<3;k++) s[k]+=d[i+k];}return {n,mean:s.map(v=>Math.round(v/n))};},id);
const drop=(sel,name,data)=>page.evaluate(([sel,name,b64])=>{
  const t=new DataTransfer();t.items.add(new File([Uint8Array.from(atob(b64),c=>c.charCodeAt(0))],name));
  for (const n of ["dragenter","dragover","drop"]) document.querySelector(sel).dispatchEvent(new DragEvent(n,{dataTransfer:t,bubbles:true,cancelable:true}));
},[sel,name,data.toString("base64")]);
const choose=async path=>{await page.waitForSelector("dialog[open] .list button");await page.fill("dialog input","");await page.fill("dialog input",path);await page.keyboard.press("Enter");};
const clock=async(name,f)=>{const t=Date.now();await f();times[name]=((Date.now()-t)/1000).toFixed(2)+" s";};

try {
  await page.goto(url);await page.locator("#pick-game").waitFor();await shot("1 start");
  // The tour is offered once. Without a game it explains only the first step and goes on by itself.
  await page.getByText("New here?").waitFor();await page.getByRole("button",{name:"Take the tour"}).click();
  const tip=t=>page.locator(".tip h2",{hasText:t}).waitFor(),next=()=>page.locator(".tip").getByRole("button",{name:/Next|Finish|Done/}).click();
  await tip("First, your game");await shot("0 tour");
  // 1. The game
  assert(!page.url().includes("#"),"the key stays out of the address");
  await clock("open the game",async()=>{
    if (real) {await page.click("#pick-game");await choose(game);await page.locator("dialog footer .main").click();}
    else await page.evaluate(()=>{});
    if (!real) {
      const key=new URL(url).hash.slice(1);
      await page.evaluate(([key,path])=>fetch("/api/open-game",{method:"POST",headers:{"x-key":key},body:JSON.stringify({path})}),[key,game]);
    }
    await page.locator("body[data-screen=drop]").waitFor({timeout:+(process.env.WAIT ?? 180000)});
  });
  // Every step, some done by the person and some shown.
  await tip("Drop your image here");const inside=()=>page.waitForFunction(()=>{const r=document.querySelector(".tip").getBoundingClientRect();return r.left>=0 && r.top>=0 && r.right<=innerWidth+1 && r.bottom<=innerHeight+1;},null,{timeout:2000}).then(()=>true,()=>false);
  await next();await tip("Choose how it is used");await shot("0 tour used");await page.click("[data-use=front]");await tip("Everybody wears it");assert(await inside());
  await page.locator(".player").first().click();await tip("Turn the model");await next();await tip("Paint one by hand");assert(await inside());
  await page.locator("#about .hand button").first().click();await tip("Keep working in your paint program");await next();await tip("Save your design");
  await page.click("#save");await tip("Put it in the game");await page.setViewportSize({width:1024,height:576});await page.waitForTimeout(400);assert(await inside(),"small window");await shot("0 tour small");
  await page.setViewportSize({width,height});await page.click("#export");await tip("That's all");await until(()=>!window.uniformMaker.state.practice);assert.equal((await state()).art,null);await next();
  await until(()=>!window.uniformMaker.tour.on);await page.locator("body[data-screen=drop]").waitFor();
  assert.equal((await page.locator("#first-shirts .shirt").count())>=3,true);await page.waitForTimeout(600);await shot("2 drop");
  // What cannot work yet says what comes first.
  await page.click("#export",{force:true});await page.getByText("First drop an image or pick a ready design.").waitFor();

  // 2. An image: everybody wears it
  await clock("everybody, first time",async()=>{await drop("#cloth","Night stripes.png",stripes([250,205,60],[25,40,96]));await page.locator("body[data-screen=room]").waitFor();await drawn();});
  await shot("3 wall");assert(await page.locator("#toast").isHidden(),"the hint is gone once it is done");assert.equal((await state()).art.name,"Night stripes.png");
  const first=await look(0);assert(first.n>200);
  await page.click("#show-old");await until(()=>window.uniformMaker.wall.cards.slice(0,10).every(c=>window.uniformMaker.wall.good(c)));
  assert.notDeepEqual((await look(0)).mean,first.mean);await shot("4 originals");await page.click("#show-new");
  for (const use of ["front","fabric"]) {await page.click(`[data-use=${use}]`);await until(u=>window.uniformMaker.state.art.use===u,use);}

  // 4. Watch the file, and save it as Photoshop does: a new file in place of the old one
  const file=join(folder("art"),"Night stripes.png");writeFileSync(file,stripes([250,205,60],[25,40,96]));
  await page.getByRole("switch",{name:"Watch this file"}).first().click();await choose(file);await page.locator("dialog footer .main").click();
  await page.locator("#art [role=switch][aria-checked=true]").waitFor();await drawn();
  await clock("everybody, after a save",async()=>{
    writeFileSync(file+".tmp",stripes([255,255,255],[190,24,44]));renameSync(file+".tmp",file);
    await until(()=>window.uniformMaker.state.watched[0]?.updates===1);await drawn();
  });
  const red=await look(0);assert(red.mean[0]>first.mean[0],`${first.mean} then ${red.mean}`);await shot("5 after a save");

  // The tour in the middle of the work, ended with Escape: everything is back, also the watched file.
  {
    const mine=await state();await page.click("#menu summary");await page.click("#tour");await tip("Drop your image here");await next();await tip("Choose how it is used");
    await page.keyboard.press("Escape");await until(()=>!window.uniformMaker.tour.on && !window.uniformMaker.state.practice);
    const back=await state();for (const k of ["art","logo","starter","name","own","unsaved","canUndo"]) assert.deepEqual(back[k],mine[k],k);
    assert.equal(back.watched[0].path,mine.watched[0].path);await drawn();
  }
  // Undo and redo
  await page.click("[data-use=front]");await until(()=>window.uniformMaker.state.art.use==="front");await page.keyboard.press("Control+z");await until(()=>window.uniformMaker.state.art.use==="fabric");
  await page.keyboard.press("Control+Shift+z");await until(()=>window.uniformMaker.state.art.use==="front");await page.keyboard.press("Control+z");await until(()=>window.uniformMaker.state.art.use==="fabric");await drawn();

  // Krita's own file is a picture like any other. GIMP's own is answered with what to do.
  const painted=n=>readFileSync(new URL("editors/"+n,import.meta.url));
  await drop("#art","Painted.kra",painted("krita.kra"));await until(()=>window.uniformMaker.state.art.name==="Painted.kra");await drawn();
  await page.keyboard.press("Control+z");await until(()=>window.uniformMaker.state.art.name==="Night stripes.png");
  await drop("#art","Painted.xcf",painted("gimp.xcf"));await page.getByText("only GIMP can read it").waitFor();assert.equal((await state()).art.name,"Night stripes.png");await drawn();
  if (/400/.test(wrong.at(-1))) wrong.pop();

  // 3. One character, near and far
  await clock("one character to turn",async()=>{await page.locator(".player").first().click();await until(()=>window.uniformMaker.turner?.now?.sides[1].painted.size>0);});
  const seen=()=>page.evaluate(()=>{const t=window.uniformMaker.turner,c=document.createElement("canvas");t.render(performance.now());c.width=t.canvas.width;c.height=t.canvas.height;const x=c.getContext("2d");x.drawImage(t.canvas,0,0);
    const half=k=>{const d=x.getImageData(k*c.width/2,0,c.width/2,c.height).data;let n=0;for (let i=3;i<d.length;i+=4) n+=d[i]>0;return n;};return [half(0),half(1)];});
  const near=await seen();assert(near[0]>5000 && near[1]>5000,`the models are visible: ${near}`);await shot("6 one front");
  await page.click("[data-turn='180']");await page.waitForTimeout(900);await shot("7 one back");
  await page.click("#far");await until(()=>window.uniformMaker.turner.now.far && !window.uniformMaker.turner.working);assert((await seen())[1]>3000);await shot("8 far away");await page.click("#near");

  // What is for everybody stays in reach beside what is for one.
  assert(await page.locator("#about").isVisible() && !await page.locator("#art").isVisible());await page.click("#tab-all");assert(await page.locator("#art").isVisible());await shot("8 one, everybody's side");
  await page.keyboard.press("ArrowRight");assert(await page.locator("#about").isVisible());

  // 5. Paint one by hand
  await page.getByRole("button",{name:"Get the pictures to paint"}).click();await page.getByText("Watching the folder").waitFor();
  const id=0,paintIn=(await state()).watched.find(w=>w.slot.character===id).path;assert(paintIn.startsWith(documents));
  const pictures=readdirSync(paintIn).filter(n=>n.endsWith(".png"));assert(pictures.length>0);
  const before=(await state()).stamps;
  {
    const f=join(paintIn,pictures[0]),old=readFileSync(f),w=old.readUInt32BE(16),h=old.readUInt32BE(20);
    writeFileSync(f,png(w,h,()=>[0,220,90,255]));
  }
  await until(id=>window.uniformMaker.state.own[id]?.touched,id);
  const after=(await state()).stamps;assert.deepEqual(after.map((v,i)=>v===before[i] ? -1 : i).filter(i=>i>=0),[id],"only this character is drawn again");
  await page.waitForTimeout(1200);await shot("9 painted by hand");await page.click("#back");await drawn();

  // A ready design, a color and a logo
  await page.click("#fold-ready summary");await page.locator("#shirts .shirt").nth(2).click();await until(()=>window.uniformMaker.state.starter);
  await page.locator("#colors input").first().evaluate(e=>{for (const [v,n] of [["#112233","input"],["#2040a0","input"],["#2040a0","change"]]) {e.value=v;e.dispatchEvent(new Event(n,{bubbles:true}));}});
  await until(()=>JSON.stringify(window.uniformMaker.state.starter.colors[0])==="[32,64,160]");
  await drop("#logo","Star.png",png(128,128,(x,y)=>[255,255,255,Math.hypot(x-64,y-64)<56 ? 255 : 0]));await until(()=>window.uniformMaker.state.logo);
  await page.locator("#art").getByRole("button",{name:"Remove"}).click();await until(()=>!window.uniformMaker.state.art);await drawn();await shot("10 ready design");

  // 6. Save, start again, open
  await page.fill("#name","Harbor Night");await page.keyboard.press("Enter");await until(()=>window.uniformMaker.state.name==="Harbor Night");
  const kept=await state(),saving=page.waitForEvent("download");await page.click("#save");const design=join(work,"kept.uniform");await (await saving).saveAs(design);
  const text=readFileSync(design,"utf8");assert(text.length>500 && !/tex1_/.test(text));
  await until(()=>!window.uniformMaker.state.unsaved);await page.click("#menu summary");await page.click("#new");await page.locator("body[data-screen=drop]").waitFor();
  await drop("body","Harbor Night.uniform",readFileSync(design));await page.locator("body[data-screen=room]").waitFor();
  const again=await state();const plain=v=>v && {...v,mark:0};for (const k of ["name","art","logo","starter","own","keepOnePart"]) assert.deepEqual(["art","logo"].includes(k) ? plain(again[k]) : again[k],["art","logo"].includes(k) ? plain(kept[k]) : kept[k],k);
  await drawn();

  // 7. Export: a made-up Rio, a folder, and Front Office
  const rio=folder("Rio user");folder("Rio user/Config");const other=folder("Rio user/TexturePacks/Somebody else");writeFileSync(join(other,"tex1_a.png"),"x");
  await page.click("#export");await page.locator("dialog").getByRole("button",{name:/Choose folder|Change/}).click();await choose(rio);await page.getByRole("button",{name:"Use this folder"}).click();
  await shot("11 export");
  await clock("a pack for Rio",async()=>{await page.getByRole("button",{name:"Add to Project Rio"}).click();await page.getByText("Added to Project Rio").waitFor({timeout:300000});});
  await shot("12 added");
  const pack=join(rio,"TexturePacks","Harbor Night");assert(existsSync(join(pack,"Made by Uniform Maker.txt")));
  const count=readdirSync(pack).filter(n=>/^tex1_.*\.png$/.test(n)).length;assert(count>1);
  assert.deepEqual(readdirSync(join(rio,"TexturePacks")).sort(),["Harbor Night","Somebody else"]);assert.deepEqual(readdirSync(join(rio,"Config")),[]);assert.equal(readFileSync(join(other,"tex1_a.png"),"utf8"),"x");
  await page.getByRole("button",{name:"Done"}).click();
  await page.click("#export");await page.locator(".way").nth(1).click();await page.locator("dialog").getByRole("button",{name:/Choose folder|Change/}).click();
  const league=folder("League");await choose(league);await page.getByRole("button",{name:"Use this folder"}).click();await shot("13 league");
  await page.getByRole("button",{name:"Save the pictures"}).click();await page.locator("dialog h2",{hasText:"Saved"}).waitFor({timeout:300000});
  assert(existsSync(join(league,"Harbor Night")));await page.getByRole("button",{name:"Done"}).click();
  if (process.env.KEEP) {cpSync(pack,join(process.env.KEEP,"rio"),{recursive:true});cpSync(join(league,"Harbor Night"),join(process.env.KEEP,"league"),{recursive:true});cpSync(design,join(process.env.KEEP,"Harbor Night.uniform"));}

  // Finished textures under Rio's names find their character. One from a league pack does not.
  const name=real ? readdirSync(pack).filter(n=>/^tex1_.*\.png$/.test(n) && !n.includes("_mip")).sort()[0] : "tex1_64x64_invented9_14.png";
  const [,w,h]=/tex1_(\d+)x(\d+)_/.exec(name).map(Number),stamps=(await state()).stamps;
  await page.evaluate(files=>{
    const t=new DataTransfer();for (const [n,b] of files) t.items.add(new File([Uint8Array.from(atob(b),c=>c.charCodeAt(0))],n));
    for (const e of ["dragenter","dragover","drop"]) document.querySelector("#wall").dispatchEvent(new DragEvent(e,{dataTransfer:t,bubbles:true,cancelable:true}));
  },[[name,png(w,h,()=>[255,0,200,255]).toString("base64")],["tex1_64x64_0123456789abcdef_14.png",png(64,64,()=>[1,2,3,255]).toString("base64")]]);
  await page.getByText("Some pictures were added").waitFor();assert.match(await page.locator("dialog .in").innerText(),/^Added to .+\.\s+tex1_64x64_0123456789abcdef_14\.png belongs to no character/);await shot("14 textures");
  await page.locator("dialog").getByRole("button",{name:"OK",exact:true}).click();await drawn();
  const moved=(await state()).stamps.filter((v,i)=>v!==stamps[i]).length;assert(moved>0 && moved<54,`${moved} characters drawn again`);
  await page.click("#undo");await until(old=>JSON.stringify(window.uniformMaker.state.own)===old,JSON.stringify(again.own));
  // A picture that several characters share: asked once, without blocking, and the export brings the code.
  const pair=real ? ["Red Toad","Blue Toad"] : ["Player 21","Player 22"],ids=await page.evaluate(n=>n.map(n=>window.uniformMaker.wall.cards.find(c=>c.info.name===n).info.id),pair);
  await page.evaluate(id=>window.uniformMaker.wall.pick(id),ids[0]);await page.getByRole("button",{name:"Get the pictures to paint"}).click();await page.getByText("Watching the folder").waitFor();
  const toad=(await state()).watched.find(x=>x.slot.character===ids[0]).path,pic=join(toad,readdirSync(toad).filter(n=>n.endsWith(".png")).sort()[0]);
  const save=c=>{const old=readFileSync(pic);writeFileSync(pic,png(old.readUInt32BE(16),old.readUInt32BE(20),()=>c));};
  const asks=page.locator(".one .ask"),paints=id=>page.evaluate(id=>window.uniformMaker.state.own[id]?.touched ?? 0,id);
  save([230,40,160,255]);await asks.waitFor();assert.match(await asks.innerText(),new RegExp(`${pair[0]} shares (the picture|pictures) you painted`));await page.waitForTimeout(700);await shot("15 shared picture");assert.equal(await paints(ids[1]),0);
  await asks.getByRole("button",{name:"Everyone who shares it"}).click();await until(id=>window.uniformMaker.state.own[id]?.touched,ids[1]);await asks.waitFor({state:"detached"});
  const then=(await state()).stamps[ids[1]];save([40,120,230,255]);await until(([id,s])=>window.uniformMaker.state.stamps[id]!==s,[ids[1],then]);await page.waitForTimeout(500);assert.equal(await asks.count(),0,"asked only once");
  await page.getByRole("button",{name:"Back to automatic"}).click();await page.getByRole("button",{name:"Remove it"}).click();await until(ids=>ids.every(i=>!window.uniformMaker.state.own[i]?.touched),ids);
  await page.getByRole("button",{name:"Get the pictures to paint"}).click();await page.getByText("Watching the folder").waitFor();save([250,200,30,255]);await asks.waitFor();
  await asks.getByRole("button",{name:`Only ${pair[0]}`}).click();await asks.waitFor({state:"detached"});assert.equal(await paints(ids[1]),0);await page.click("#back");await drawn();
  await page.click("#export");await page.getByRole("button",{name:"Add to Project Rio"}).click();await page.getByText("This pack needs a small code in Rio").waitFor({timeout:300000});await page.waitForTimeout(300);await shot("16 code for Rio");
  assert(existsSync(join(pack,"Code for Rio.txt")));const code=await page.locator(".code textarea").inputValue();assert(code.split("\n").length>=(real ? 60 : 1));
  if (chrome) await page.context().grantPermissions(["clipboard-read","clipboard-write"]);
  await page.getByRole("button",{name:"Copy the code"}).click();await page.getByRole("button",{name:"Copied"}).waitFor();if (chrome) assert.equal(await page.evaluate(()=>navigator.clipboard.readText()),code);
  await page.getByRole("button",{name:"Done"}).click();const last=await state();
  await page.click("#menu summary");await page.click("#help");const facts=await page.locator("#facts").innerText();assert(facts.includes(await page.locator("#version").innerText()) && /\d+\.\d+\.\d+/.test(facts));
  await page.getByRole("button",{name:"Copy these lines"}).click();await page.getByRole("button",{name:"Copied"}).waitFor();await page.waitForTimeout(300);await shot("17 version and help");await page.getByRole("button",{name:"Done"}).click();
  await page.click("#menu summary");await page.click("#quit");await page.getByText("Uniform Maker is closed").waitFor();
  await new Promise(ok=>app.exitCode===null ? app.once("exit",ok) : ok());
  assert.deepEqual(Object.keys(JSON.parse(readFileSync(join(home,"last.uniform"),"utf8")).own).sort(),Object.keys(last.own).sort(),"the design is kept for the next start");
  assert.deepEqual(wrong,[]);console.log("window ok",{pictures:count,...times});
} catch (e) {
  await shot("failed").catch?.(()=>{});console.error("wrong so far:",wrong);throw e;
} finally {
  await browser.close();app.kill();rmSync(work,{recursive:true,force:true});
}
