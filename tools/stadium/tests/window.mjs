// Drives the real window in a browser, with and without 3D graphics.
//   MSSB_DISC=disc PLAYWRIGHT=path/to/node_modules/playwright PARK_EDITOR=path/to/binary node tests/window.mjs
import assert from "node:assert/strict";
import {spawn} from "node:child_process";
import {createRequire} from "node:module";
import {mkdtemp,readFile,readdir,rm,writeFile} from "node:fs/promises";
import {tmpdir} from "node:os";
import {join,resolve} from "node:path";

const {MSSB_DISC,PLAYWRIGHT,PARK_EDITOR,BROWSER_ARGS="--use-angle=vulkan --enable-features=Vulkan"}=process.env;
const {chromium}=createRequire(import.meta.url)(resolve(PLAYWRIGHT));
const work=await mkdtemp(join(tmpdir(),"park-window-"));
const app=spawn(PARK_EDITOR,["--no-open","--game",MSSB_DISC],{stdio:["ignore","pipe","inherit"]});
const url=await new Promise(ok=>app.stdout.on("data",d=>{const m=/http\S+/.exec(d);if (m) ok(m[0]);}));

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
    const study=JSON.parse(await readFile(await draft.path(),"utf8"));
    assert.equal(study.rules.wall.left,74);
    await page.click("#dialog button");
    await page.click("#layout");
    await page.locator(".lay-preset",{hasText:"Stock"}).click();
    await page.click("#closeLayout");
    assert(await page.locator("#export").isEnabled());
    await page.setInputFiles("#project",await draft.path());
    await page.getByText("Open the other design",{exact:true}).click();
    await page.waitForFunction(()=>document.querySelector("#layout").textContent==="Offline layout");
    await page.click("#layout");
    assert.equal(await page.locator('input[aria-label="Left wall height"]').inputValue(),"74");
    await page.click("#closeLayout");
    await page.locator("nav .park",{hasText:"Yoshi Park"}).click();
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

try {
  await session("3D",BROWSER_ARGS.split(" "));
  await session("without 3D",[],()=>{HTMLCanvasElement.prototype.getContext=()=>null;});
} finally {app.kill();await rm(work,{recursive:true,force:true});}
