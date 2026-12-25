// Drives the real window in a browser, with and without 3D graphics.
//   MSSB_DISC=disc PLAYWRIGHT=path/to/node_modules/playwright PARK_EDITOR=path/to/binary node tests/window.mjs
import assert from "node:assert/strict";
import {execFileSync,spawn} from "node:child_process";
import {createRequire} from "node:module";
import {mkdtemp,readFile,readdir,rm,writeFile} from "node:fs/promises";
import {tmpdir} from "node:os";
import {join,resolve} from "node:path";

const {MSSB_DISC,PLAYWRIGHT,PARK_EDITOR,BROWSER_ARGS="--use-angle=vulkan --enable-features=Vulkan"}=process.env;
const {chromium}=createRequire(import.meta.url)(resolve(PLAYWRIGHT));
const work=await mkdtemp(join(tmpdir(),"park-window-"));
const app=spawn(PARK_EDITOR,["--no-open","--game",MSSB_DISC],{stdio:["ignore","pipe","inherit"]});
const url=await new Promise(ok=>app.stdout.on("data",d=>{const m=/http\S+/.exec(d);if (m) ok(m[0]);}));

/** The wall editor, from the keyboard to a finished private copy. */
async function walls(page,name,{ready,wall,verdict,saved}) {
  const changes=async()=>(await wall()).changes,flat=name!=="3D";
  // The pictures and the wall are shown together, from the real changed file.
  if (!flat) {
    const heights=()=>page.evaluate(()=>{const v=window.parkEditor.view,m=v.meshes.filter((_,i)=>v.moved.has(i));
      return [v.moved.size,Math.max(...m.flatMap(x=>{const a=x.geometry.attributes.position.array,out=[];
        for (let i=0;i<a.length;i+=3) if (a[i]<-41 && a[i]>-56 && Math.hypot(a[i],a[i+2])<85) out.push(a[i+1]);return out;})),v.own.size];});
    const [moved,top,own]=await heights();
    assert.ok(moved>3 && Math.abs(top-7.4)<0.06 && own===1,`moved ${moved} pieces, top ${top}, pictures ${own}`);
    // The night park is another file with the same wall. It follows every change, and so does its original.
    await page.click("#night");
    const [dark,high]=await heights();
    assert.ok(dark>3 && Math.abs(high-7.4)<0.06,`at night moved ${dark} pieces, top ${high}`);
    await page.click("#compare");assert.equal((await heights())[0],0);
    await page.click("#compare");assert.equal((await heights())[0],dark);
    if (process.env.WALLS_CAPTURE) {await page.waitForTimeout(500);await page.screenshot({path:join(process.env.WALLS_CAPTURE,"night.png")});}
    await page.click("#night");
    assert.match(await page.innerText("#verdict"),/by day and at night/);
    await page.click("#compare");assert.equal((await heights())[0],0);
    await page.click("#compare");assert.equal((await heights())[0],moved);
    assert.equal(await page.evaluate(()=>window.parkEditor.view.marks.children.length),15,"outline and one dot per point");
  }
  // Undo reaches back past the study, and redo returns.
  await page.click("#undo");assert.deepEqual(await changes(),[]);
  assert(await page.locator("#buildWall").isDisabled() && await page.locator("#saveWall").isDisabled());
  await page.keyboard.press("Control+Shift+z");assert.equal((await changes()).length,4);
  await page.click("#reset-wall");await verdict("Original wall");

  // Keyboard only: pick center in the drawing from home, raise it, move on, then bring it closer in the drawing from above.
  await page.locator('.plans figure:nth-child(2) .w-dot[tabindex="0"]').focus();
  for (let i=0;i<14;i++) await page.keyboard.press("ArrowLeft");
  for (let i=0;i<8;i++) await page.keyboard.press("ArrowRight");
  for (const k of ["PageUp","PageUp","ArrowUp"]) await page.keyboard.press(k);
  assert.deepEqual(await changes(),[[8,6.1,0]]);
  await page.locator('.plans figure:nth-child(1) .w-dot[tabindex="0"]').focus();
  for (const k of ["PageDown","PageDown","ArrowDown"]) await page.keyboard.press(k);
  assert.deepEqual(await changes(),[[8,6.1,2.1]]);
  assert.equal(await page.evaluate(()=>document.activeElement.getAttribute("aria-valuetext")),"2.1 units");
  await verdict("Passed");

  // A check that answers while someone types must not wipe the typing.
  let answer;const held=new Promise(r=>{answer=r;});
  await page.route("**/api/shape",async r=>{await held;await r.continue();});
  await page.locator("#wall-top").press("ArrowUp");
  const waiting=await changes();assert.notDeepEqual(waiting,[[8,6.1,2.1]]);
  await page.fill("#wall-top","9");
  const arrived=page.waitForResponse("**/api/shape");answer();await arrived;await verdict("Passed");
  assert.equal(await page.inputValue("#wall-top"),"9");
  await page.locator("#wall-top").press("Enter");assert.deepEqual(await changes(),[[8,9,2.1]]);
  await page.unroute("**/api/shape");
  while (JSON.stringify(await changes())!=="[[8,6.1,2.1]]") await page.click("#undo");

  // Typing stays inside the limits. Dragging is one step to undo.
  await page.fill("#wall-top","50");await page.locator("#wall-top").press("Enter");
  assert.equal(await page.inputValue("#wall-top"),"12");
  await page.fill("#wall-top","");await page.locator("#wall-top").press("Enter");
  assert.equal(await page.inputValue("#wall-top"),"12");
  await page.click("#undo");
  const dot=await page.locator('.plans figure:nth-child(2) .w-dot[aria-current="true"] .w-mark').boundingBox();
  const [x,y]=[dot.x+dot.width/2,dot.y+dot.height/2];
  await page.mouse.move(x,y);await page.mouse.down();await page.mouse.move(x,y-40,{steps:9});await page.mouse.move(x,y-30,{steps:4});await page.mouse.up();
  const [[,high]]=await changes();assert.ok(high>6.5 && high<12,"dragged to "+high);
  await page.click("#undo");assert.deepEqual(await changes(),[[8,6.1,2.1]]);
  await page.locator("#slide-top").fill("9");await page.click("#undo");assert.deepEqual(await changes(),[[8,6.1,2.1]]);

  // A whole part of the field at once. Poles keep their place. Too sharp a wall is refused with a reason, and cannot be built.
  await page.selectOption("#wall-area","Left field");await page.selectOption("#wall-point","3");
  await page.fill("#wall-top","6");await page.locator("#wall-top").press("Enter");
  assert.deepEqual((await changes()).filter(c=>c[1]===6).map(c=>c[0]),[0,1,2,3,4,5]);
  await page.selectOption("#wall-area","This point");await page.click("#reset-wall");
  await page.selectOption("#wall-point","9");
  await page.fill("#wall-top","12");await page.locator("#wall-top").press("Enter");
  await page.fill("#wall-inward","8");await page.locator("#wall-inward").press("Enter");
  await verdict("too sharp");
  await page.click("#buildWall");await page.waitForFunction(()=>document.getElementById("message").textContent.includes("too sharp"));

  // A wall design holds no pictures and no game data, and opens beside the pictures of the same park.
  await page.selectOption("#wall-start","Shorter center");await verdict("Passed");
  await page.fill("#name","Harbor wall");
  const [d]=await Promise.all([page.waitForEvent("download"),page.click("#saveWall")]);
  assert.equal(d.suggestedFilename(),"Harbor wall.park-walls.json");
  const text=await readFile(await d.path(),"utf8"),file=join(work,name+".park-walls.json");await writeFile(file,text);
  assert.deepEqual([JSON.parse(text).name,JSON.parse(text).points.length,text.length<2000],["Harbor wall",8,true]);
  await page.click("#picturesMode");
  assert(await page.locator("#export").isVisible() && await page.locator("#plans").isHidden());
  assert.equal(await page.inputValue("#name"),"Harbor Foxes");
  await page.click("#export");assert.match(await page.locator("#dialog").innerText(),/changed wall is not in the pack/);
  await page.getByRole("button",{name:"Cancel"}).click();
  // A league never gets a changed wall.
  await page.click("#league");await page.locator(".league-action",{hasText:"Share this park"}).click();
  assert.match(await page.locator("#dialog").innerText(),/always uses the original wall/);
  await page.getByRole("button",{name:"Close",exact:true}).click();
  await page.click("#wallsMode");await page.click("#reset-wall");
  await page.setInputFiles("#project",file);await page.waitForFunction(()=>window.parkEditor.wall.name==="Harbor wall");
  assert.equal((await changes()).length,8);await verdict("Passed");
  await page.setInputFiles("#project",{name:"x.json",mimeType:"application/json",buffer:Buffer.from(text.replace("yoshi","x").replace('"point": 8','"point": 80'))});
  await page.waitForFunction(()=>document.getElementById("message").textContent.includes("no point 80"));

  // The private copy: a taken name is refused, stopping keeps nothing, and a finished copy can be compared.
  const folder=await mkdtemp(join(work,"copies "));
  await page.route("**/api/copy",r=>r.continue({postData:JSON.stringify({...r.request().postDataJSON(),folder})}));
  await page.click("#buildWall");await page.getByText(/GB free here/).waitFor();
  const label=page.getByLabel("New folder name"),build=page.getByRole("button",{name:"Build",exact:true});
  assert.equal(await label.inputValue(),"Mario Stadium - Harbor wall");
  if (flat || !/\.iso$/i.test(MSSB_DISC)) {
    await writeFile(join(folder,"taken"),"");await label.fill("taken");await build.click();
    await page.locator("#dialog [role=alert]").waitFor();
    assert.deepEqual(await readdir(folder),["taken"]);
    await page.getByRole("button",{name:"Close",exact:true}).click();
  } else {
    await build.click();await page.getByRole("button",{name:"Stop"}).click();
    await page.getByText("Stopped. Nothing was kept.").waitFor();assert.deepEqual(await readdir(folder),[]);
    await build.click();await page.getByText("Your copy is ready").waitFor({timeout:180000});
    if (process.env.WALLS_CAPTURE) await page.screenshot({path:join(process.env.WALLS_CAPTURE,"copy ready.png")});
    await page.getByRole("button",{name:"Done"}).click();
    const copy=join(folder,"Mario Stadium - Harbor wall");
    assert.deepEqual((await readdir(copy)).sort(),["Build.json","Design.park-walls.json","Park.check.json","Private park.iso"]);
    await page.click("#compareCopies");
    await page.route("**/api/compare",r=>r.continue({postData:JSON.stringify({...r.request().postDataJSON(),folder:copy})}));
    const check=await readFile(join(copy,"Park.check.json"),"utf8"),give=buffer=>page.setInputFiles("#dialog input[type=file]",{name:"c.json",mimeType:"application/json",buffer:Buffer.from(buffer)});
    const go=page.getByRole("button",{name:"Read my copy and compare"});
    await give(check.replace(/("collisionSha256": ")./,"$1"+"g"));await go.click();await page.getByText("lowercase hex digits").waitFor();
    await give(check);await go.click();await page.getByText("byte for byte").waitFor({timeout:60000});
    await page.getByRole("button",{name:"Close",exact:true}).click();
  }
  await page.unroute("**/api/copy");

  // Every park has its own wall. Toy Field says why it has none.
  for (const [park,example] of [["Bowser Castle","Higher walls"],["Wario Palace","Desert fortress"],["Yoshi Park","Deeper park"],["Peach Garden","Closer corners"],["DK Jungle","Closer jungle"]]) {
    await page.locator("nav .park",{hasText:park}).click();
    const leave=page.getByRole("button",{name:"Leave without saving"});
    await leave.click();await ready(park);
    await page.selectOption("#wall-start",example);await verdict("Passed");
    if (process.env.WALLS_CAPTURE) {await page.waitForTimeout(600);await page.screenshot({path:join(process.env.WALLS_CAPTURE,name+" "+park+".png")});}
  }
  await page.locator("nav .park",{hasText:"Toy Field"}).click();await page.getByRole("button",{name:"Leave without saving"}).click();await ready("Toy Field");
  await verdict("scoring pads");assert.equal(await page.locator(".w-dot").count(),0);
  // Opening a wall for another park opens that park, and pictures come back with their own file.
  await page.setInputFiles("#project",file);await ready("Mario Stadium");await verdict("Passed");
  assert.equal((await wall()).name,"Harbor wall");
  await page.click("#picturesMode");
}

async function session(name,args,init) {
  const browser=await chromium.launch({args,executablePath:process.env.CHROMIUM});
  const page=await browser.newPage({viewport:{width:1280,height:800}});
  const errors=[];
  page.on("pageerror",e=>errors.push(e.message));
  if (init) await page.addInitScript(init);
  await page.goto(url);
  const ready=park=>page.waitForFunction(n=>window.parkEditor.park?.name===n && document.getElementById("busy").hidden,park);
  const message=()=>page.locator("#message").textContent();
  // Made in the page, so no picture files are needed.
  const art=async colour=>Buffer.from(await page.evaluate(async c=>{
    const x=new OffscreenCanvas(300,200),g=x.getContext("2d");g.fillStyle=c;g.fillRect(20,20,260,160);
    return [...new Uint8Array(await (await x.convertToBlob({type:"image/png"})).arrayBuffer())];
  },colour));
  const put=async colour=>{
    await page.setInputFiles("#picture",{name:"a.png",mimeType:"image/png",buffer:await art(colour)});
    await page.waitForSelector("#result");
  };
  await ready("Mario Stadium");
  try {
    assert.ok(await page.locator("#export").isDisabled());

    // A black picture on added light is refused with a reason.
    await page.setInputFiles("#picture",{name:"b.png",mimeType:"image/png",buffer:await art("#000")});
    await page.waitForFunction(()=>document.getElementById("message").textContent.includes("black is invisible"));

    await page.locator("nav .surface",{hasText:"emblem"}).click();
    await put("#e02020");
    assert.ok(await page.locator("#export").isEnabled());

    // Paint that repeats: one colour is enough, and the warnings say so before anything is exported.
    await page.locator("nav .surface",{hasText:"Outfield wall"}).first().click();
    await page.locator(".plain input").fill("#204080");
    await page.waitForSelector("#result");
    assert.match(await page.locator("#panel").innerText(),/Repeats\.[\s\S]*Shared\./);
    await page.getByRole("slider",{name:"Copies"}).fill("3");
    assert.ok(await page.locator("#visit").isEnabled());
    await page.waitForTimeout(400);
    await page.getByRole("button",{name:"Remove"}).click();

    // Grass brings its own ragged edge, and taking the grass away takes the edge away too.
    await page.locator("nav .surface",{hasText:"Grass"}).first().click();
    await page.locator(".plain input").fill("#205030");
    if (name==="3D") {
      await page.waitForFunction(()=>window.parkEditor.view.own.has("edge") && window.parkEditor.view.own.has("mario-grass"));
      await page.getByRole("button",{name:"Remove"}).click();
      await page.waitForFunction(()=>window.parkEditor.view.own.size===1);
      // A sky says how far its picture reaches, and which places only store it.
      await page.locator("nav .surface",{hasText:"Sky colour"}).click();
      await page.locator(".plain input").fill("#101838");
      await page.waitForFunction(()=>window.parkEditor.view.own.has("mario-sky-colour"));
      const about=await page.locator("#panel").innerText();
      assert.match(about,/Shared\.[^\n]*Mario Stadium practice, Bowser Castle practice/);
      assert.match(about,/Stored, never shown:[^\n]*Yoshi Park/);
      assert.equal(await page.getByRole("slider").count(),0);
      await page.getByRole("button",{name:"Remove"}).click();
      await page.waitForFunction(()=>window.parkEditor.view.own.size===1);
      // A picture that also colours the foul lines says so, and keeps them white until told otherwise.
      await page.locator("nav .surface",{hasText:"Light tower boards"}).click();
      await put("#101838");
      assert.match(await page.locator("#panel").innerText(),/foul lines on the outfield wall\. Left line: 37% across, 23% down\. Right line: 69% across, 27% down\./);
      const keep=page.getByLabel("Keep the foul lines on the wall white"),shown=()=>page.locator("#result").getAttribute("src");
      assert.ok(await keep.isChecked());
      const white=await shown();
      await keep.uncheck();await page.waitForFunction(s=>document.getElementById("result").src!==s,white);
      await page.evaluate(()=>{document.getElementById("result").id="old";});
      await put("#101838");assert.ok(!await keep.isChecked(),"a new picture keeps the choice");
      await keep.check();await page.waitForFunction(s=>document.getElementById("result").src===s,white);
      await page.getByRole("button",{name:"Remove"}).click();
      await page.waitForFunction(()=>window.parkEditor.view.own.size===1);
      // Night and the set cameras.
      await page.click("#night");
      assert.equal(await page.evaluate(()=>window.parkEditor.view.shown),1);
      await page.selectOption("#spot","homerun");
      assert.ok(await page.evaluate(()=>{const v=window.parkEditor.view;v.paint();return Math.abs(v.camera.position.z+50)<0.01 && v.camera.position.y>9.9;}));
      await page.click("#night");
    } else await page.getByRole("button",{name:"Remove"}).click();

    // An original comes back unchanged, edited, and in a folder with others.
    await page.locator("nav .surface",{hasText:"Clouds"}).first().click();
    const row=page.locator('nav .surface[aria-current="true"] small'),[own]=await Promise.all([page.waitForEvent("download"),page.click("text=Save original")]);
    assert.equal(own.suggestedFilename(),"mario-clouds.original.png");
    const stock=await readFile(await own.path());
    await page.setInputFiles("#picture",{name:"mario-clouds.original (1).png",mimeType:"image/png",buffer:stock});
    await page.getByText("This is the unchanged original.").waitFor();
    assert.equal(await row.innerText(),"Original");
    const edit=async()=>Buffer.from(await page.evaluate(async()=>{
      const i=await createImageBitmap(document.getElementById("result")),x=new OffscreenCanvas(i.width,i.height),g=x.getContext("2d");
      g.drawImage(i,0,0);g.fillStyle="#e040a0";g.fillRect(40,100,200,60);
      return [...new Uint8Array(await (await x.convertToBlob({type:"image/png"})).arrayBuffer())];}));
    const edited=await edit();
    await page.setInputFiles("#picture",{name:"my clouds.png",mimeType:"image/png",buffer:edited});
    await page.getByText("It lies exactly where the original lies.").waitFor();
    assert.equal(await row.innerText(),"Your picture");
    assert.ok(await page.getByLabel("Same layout as the original").isChecked());assert.equal(await page.getByRole("slider").count(),0);
    if (name==="3D") assert.ok(await page.evaluate(()=>window.parkEditor.view.own.has("mario-clouds")));
    await page.getByLabel("Same layout as the original").uncheck();await page.getByRole("slider",{name:"Copies"}).waitFor();
    await page.getByRole("button",{name:"Remove"}).click();await page.getByText("Drop a PNG here").waitFor();
    const all="All pictures "+name;
    await page.route("**/api/save-pictures",r=>r.continue({postData:JSON.stringify({...r.request().postDataJSON(),folder:work})}));
    await page.click("#originals");await page.getByLabel("New folder name").fill(all);
    assert.doesNotMatch(await page.locator("#dialog").innerText(),/^(false|null|undefined)$/m);
    await page.getByRole("button",{name:"Save pictures"}).click();await page.getByText("Saved 31 pictures:").waitFor();
    await page.getByRole("button",{name:"Save pictures"}).click();await page.getByText("already exists there").waitFor();
    await page.getByRole("button",{name:"Close",exact:true}).click();
    const names=await readdir(join(work,all));assert.equal(names.length,31);
    assert.deepEqual(await readFile(join(work,all,"mario-clouds.original.png")),stock);
    const png=(name,buffer)=>({name,mimeType:"image/png",buffer}),saved31=n=>readFile(join(work,all,n));
    await page.setInputFiles("#edited",[png("mario-grass.original.png",await saved31("mario-grass.original.png")),
      png("mario-dirt.original.png",await saved31("mario-dirt.original.png")),png("mario-clouds.original.png",edited),png("dk-grass.original.png",stock)]);
    await page.waitForFunction(()=>document.getElementById("message").textContent.includes("Opened 1 edited picture: "));
    assert.match(await message(),/Skipped 2 unchanged\. Not from Mario Stadium: dk-grass/);
    await page.click("#export");
    assert.match(await page.locator("#dialog").innerText(),/made from the game's own art/);
    assert.doesNotMatch(await page.locator("#dialog").innerText(),/^(false|null|undefined)$/m);
    await page.getByRole("button",{name:"Cancel"}).click();
    await page.getByRole("button",{name:"Remove"}).click();await page.getByText("Drop a PNG here").waitFor();

    // Save and reopen gives the same file.
    const save=async()=>{const [d]=await Promise.all([page.waitForEvent("download"),page.click("#save")]);return readFile(await d.path(),"utf8");};
    await page.locator("nav .surface",{hasText:"turf"}).click();
    await page.getByRole("button",{name:"Remove"}).click();
    await page.fill("#name","Harbor Foxes");

    // The visit explains itself and refuses a program that is not there.
    await page.click("#visit");await page.waitForSelector("#dialog .visit");
    assert.match(await page.locator("#dialog").innerText(),/never your profile/);
    assert.doesNotMatch(await page.locator("#dialog").innerText(),/^(false|null|undefined)$/m);
    await page.locator("#dialog input[type=text]").fill("/no/such/rio");
    await page.getByRole("button",{name:"Take pictures"}).click();
    await page.getByText("Choose the Project Rio program itself").waitFor();
    await page.getByRole("button",{name:"Close",exact:true}).click();

    const saved=await save();
    assert.ok(!saved.includes(work) && !saved.includes(MSSB_DISC));
    const file=join(work,"a.park.json");await writeFile(file,saved);

    // Leaving with unsaved work asks first. A late answer for the old park must not land in the new one.
    await page.route("**/api/render",async r=>{await new Promise(k=>setTimeout(k,700));await r.continue();});
    await page.locator("nav .surface",{hasText:"emblem"}).click();
    await page.getByRole("slider",{name:"Size"}).fill("50");
    await page.locator("nav .park",{hasText:"Yoshi Park"}).click();
    await page.getByRole("button",{name:"Leave without saving"}).click();
    await ready("Yoshi Park");await page.waitForTimeout(1200);
    await page.unroute("**/api/render");
    assert.equal(await page.locator("#result").count(),0);
    assert.ok(await page.locator("#export").isDisabled());

    // Quick clicks end on the last park.
    for (const n of ["Peach Garden","DK Jungle","Wario Palace"]) await page.locator("nav .park",{hasText:n}).click();
    await ready("Wario Palace");

    // Opening a design leaves "Show original".
    if (name==="3D") {await page.click("#compare");assert.equal(await page.getAttribute("#compare","aria-pressed"),"true");}
    await page.setInputFiles("#project",file);
    await ready("Mario Stadium");await page.waitForSelector("#result");
    assert.equal(await page.getAttribute("#compare","aria-pressed"),"false");
    assert.equal(await page.inputValue("#name"),"Harbor Foxes");
    assert.equal(await save(),saved);

    // Export tells the whole reach first, then writes only the reported pictures.
    await page.click("#export");
    const text=await page.locator("#dialog").innerText();
    for (const place of ["Mario Stadium at night and in minigames","Mario Stadium practice"]) assert.ok(text.includes(place),place);
    assert.ok(!text.includes("Bowser Castle practice"),"stored there, but never drawn");
    const folder="Window test "+name;
    await page.route("**/api/export",r=>r.continue({postData:JSON.stringify({...r.request().postDataJSON(),folder:work})}));
    await page.getByLabel("New folder name").fill("CON");
    await page.getByRole("button",{name:"Export",exact:true}).click();
    await page.getByText("Windows reserves").waitFor();
    await page.getByLabel("New folder name").fill(folder);
    await page.getByRole("button",{name:"Export",exact:true}).click();
    await page.getByText("It replaces 1 picture.").waitFor();
    assert.deepEqual((await readdir(join(work,folder))).sort(),["park-design.json","tex1_64x64_2fc3e7db12b19785_14.png"]);
    await page.getByRole("button",{name:"Done"}).click();

    if (name==="3D") {
      const colours=()=>page.evaluate(()=>{const v=window.parkEditor.view;v.paint();const g=v.renderer.getContext(),p=new Uint8Array(4);
        g.readPixels(g.drawingBufferWidth>>1,g.drawingBufferHeight*0.6|0,1,1,g.RGBA,g.UNSIGNED_BYTE,p);return [...p];});
      await page.locator("nav .surface",{hasText:"turf"}).click();await page.waitForTimeout(300);
      await page.locator("nav .surface",{hasText:"emblem"}).click();await page.waitForTimeout(1300);
      assert.ok(await page.evaluate(()=>window.parkEditor.view.meshes.every(m=>m.material.uniforms.pulse.value<0.01)),"no highlight left on");
      const mine=await colours();assert.ok(mine[0]>150 && mine[1]<60,"picture shown in the park: "+mine);
    } else assert.ok(await page.locator("#no3d").isVisible() && await page.locator("#view").isHidden());
    // Fresh wall work happens in Walls only. The old field layout comes back when an old study is opened.
    assert(await page.locator("#layout").isHidden());
    const study={format:"mssb-park-release",version:1,game:"GYQE01-r0",team:"study",project:JSON.parse(saved),
      rules:{wall:{left:75,center:0,right:40,bend:0},hazards:"stock"}};
    const release=join(work,"old.park-release.json");await writeFile(release,JSON.stringify(study));
    await page.setInputFiles("#project",release);
    await page.waitForFunction(()=>document.querySelector("#layout").textContent==="Offline layout");
    await page.click("#layout");
    await page.locator(".lay-preset",{hasText:"Green Monster"}).click();
    assert.match(await page.innerText(".lay-proof"),/6 test shots/);
    if (name==="3D" && process.env.PARK_CAPTURE)
      await page.locator("#fieldDialog").screenshot({path:process.env.PARK_CAPTURE});
    await page.locator('input[aria-label="Left wall height"]').press("ArrowLeft");
    assert(await page.locator(".lay-untested").isVisible());
    assert(await page.locator("#export").isDisabled());
    await page.click("#saveLayout");
    await page.check("#dialog input[type=checkbox]");
    const [draft]=await Promise.all([page.waitForEvent("download"),page.click("#dialog button.main")]);
    const again=JSON.parse(await readFile(await draft.path(),"utf8"));
    assert.equal(again.rules.wall.left,74);
    await page.click("#dialog button");
    await page.click("#layout");
    await page.locator(".lay-preset",{hasText:"Stock"}).click();
    await page.click("#closeLayout");
    assert(await page.locator("#export").isEnabled() && await page.locator("#layout").isHidden());
    await page.setInputFiles("#project",await draft.path());
    await page.getByText("Open the other design",{exact:true}).click();
    await page.waitForFunction(()=>document.querySelector("#layout").textContent==="Offline layout");
    await page.click("#layout");
    assert.equal(await page.locator('input[aria-label="Left wall height"]').inputValue(),"74");

    // It moves over into Walls in one step, and then only the new wall exists.
    const wall=()=>page.evaluate(()=>window.parkEditor.wall),verdict=text=>page.waitForFunction(t=>document.getElementById("verdict")?.textContent.includes(t),text);
    await page.click("#toWalls");
    await verdict("Passed all 14 checks");
    assert.deepEqual((await wall()).changes,[[1,7.4,0],[2,7.4,0],[3,7.4,0],[4,7.4,0]]);
    assert(await page.locator("#layout").isHidden() && await page.locator("#export").isHidden());
    assert.match(await page.innerText("#saved"),/Offline wall/);
    assert.equal(await page.inputValue("#name"),"From an older study");
    await walls(page,name,{ready,wall,verdict,saved});
    await page.locator("nav .park",{hasText:"Yoshi Park"}).click();
    // The wall came from a file and did not change, so nobody asks.
    await ready("Yoshi Park");await page.click("#layout");
    await page.locator(".lay-card",{hasText:"More"}).click();
    assert(await page.locator(".lay-warning").isVisible());
    await page.click("#closeLayout");
    const dir=process.env.PARK_REHEARSAL;
    if (dir) {
      const destination=await mkdtemp(join(work,"league-"));
      await page.click("#league");
      await page.locator(".league-action",{hasText:"Prepare a matchup"}).click();
      await page.setInputFiles("#dialog input[type=file]",name==="3D" ? join(dir,"Wiggley.park-game.json") :
        ["Stadium.park-release.json","Game.park-ticket.json","Matchup.json"].map(f=>join(dir,f)));
      await page.locator("#dialog select").selectOption("home");
      await page.fill("#dialog input[type=text]",destination);
      await page.click("#dialog button.main");
      await page.waitForSelector("#dialog fieldset:nth-child(1) button:has-text('Save my check')");
      await page.locator("#dialog input[type=file]").last().setInputFiles(join(dir,"away.park-check.json"));
      await page.getByText(/Both checks agree/).waitFor();
      await page.getByRole("button",{name:"Close",exact:true}).click();
    }
    // Both samples open whole, and unsaved work is asked about first.
    await page.locator("nav .park",{hasText:"Yoshi Park"}).click();
    for (const [title,park,count] of [["Moonlight Park","Mario Stadium",31],["Ivy Lane Grounds","Peach Garden",17]]) {
      await page.fill("#name","Work in progress");
      await page.click("#samples");
      if (process.env.SAMPLES_CAPTURE) await page.screenshot({path:join(process.env.SAMPLES_CAPTURE,"list.png")});
      await page.locator("#dialog button",{hasText:title}).click();
      await page.getByText("Open the other design",{exact:true}).click();
      await ready(park);
      assert.equal(await page.inputValue("#name"),title);
      assert(await page.locator("#export").isEnabled());
      assert.equal(Object.keys(JSON.parse(await save()).designs).length,count);
      if (process.env.SAMPLES_CAPTURE) {
        await page.waitForTimeout(3000);await page.screenshot({path:join(process.env.SAMPLES_CAPTURE,name+" "+title+".png")});
      }
    }
    assert.deepEqual(errors,[]);
    console.log(name,"ok");
  } catch (e) {console.log(name,"message:",await message(),errors);throw e;} finally {await browser.close();}
}

/** What an agent made opens for the person, pictures and wall together, with the files left as they were. */
async function handover() {
  const folder=join(work,"agent work"),call=(tool,input)=>JSON.parse(execFileSync(PARK_EDITOR,
    ["call",tool,"-","--game",MSSB_DISC,"--work",folder],{input:JSON.stringify(input),stdio:["pipe","pipe","ignore"],env:{...process.env,BROWSER:"true"}}));
  call("start_design",{design:"Handed over",park:"dk-jungle"});
  call("set_surface",{design:"Handed over",surface:"dk-grass",colour:"#2030c0"});
  const {changed_wall}=call("set_wall",{design:"Handed over",example:"Higher bank"}) && call("show_design",{design:"Handed over"});
  const before=await readFile(join(folder,"Handed over.park.json"),"utf8");
  // The tool itself, without a real browser.
  const opened=call("open_in_window",{design:"Handed over"});
  const browser=await chromium.launch({executablePath:process.env.CHROMIUM});
  try {
    const page=await browser.newPage(),errors=[];
    page.on("pageerror",e=>errors.push(e.message));
    await page.goto(opened.url);
    await page.waitForFunction(()=>window.parkEditor?.park?.park==="dk-jungle" && document.getElementById("busy").hidden && window.parkEditor.wall.changes.length);
    assert.deepEqual((await page.evaluate(()=>window.parkEditor.wall.changes)).map(c=>c[0]),changed_wall.points.map(p=>p.point));
    await page.click("#picturesMode");
    assert.equal(await page.inputValue("#name"),"Handed over");
    assert.equal(await page.locator("nav .surface",{hasText:"Your picture"}).count(),1);
    assert.deepEqual(errors,[]);
  } finally {await browser.close();process.kill(opened.process);}
  assert.equal(await readFile(join(folder,"Handed over.park.json"),"utf8"),before);
  console.log("handover ok");
}

try {
  await handover();
  await session("3D",BROWSER_ARGS.split(" "));
  await session("without 3D",[],()=>{HTMLCanvasElement.prototype.getContext=()=>null;});
} finally {app.kill();await rm(work,{recursive:true,force:true});}
