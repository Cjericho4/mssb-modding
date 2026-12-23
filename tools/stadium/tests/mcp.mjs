// Drives the MCP server with the official TypeScript client library, which is only a test tool here.
//   MCP_CLIENT=FOLDER_WITH_node_modules PARK_EDITOR=target/release/mssb-park-editor [MSSB_DISC=GAME] node tests/mcp.mjs
// FOLDER holds @modelcontextprotocol/client (current protocol) and @modelcontextprotocol/sdk (1.x, older protocol).
import assert from "node:assert/strict";
import {mkdtemp,readdir,rm} from "node:fs/promises";
import {tmpdir} from "node:os";
import {join} from "node:path";
import {createRequire} from "node:module";
import {pathToFileURL} from "node:url";

const {MCP_CLIENT,PARK_EDITOR,MSSB_DISC}=process.env,need=createRequire(join(MCP_CLIENT,"x.js"));
const load=async name=>import(pathToFileURL(need.resolve(name)));
const [now,nowIo,old,oldIo]=await Promise.all(["@modelcontextprotocol/client","@modelcontextprotocol/client/stdio",
  "@modelcontextprotocol/sdk/client/index.js","@modelcontextprotocol/sdk/client/stdio.js"].map(load));
const info={name:"park-editor-test",version:"1"};

async function session(title,Client,Transport,options,callWith) {
  const work=await mkdtemp(join(tmpdir(),"park mcp "));
  const client=new Client(info,options),stray=[];
  client.onerror=e=>stray.push(e);
  const transport=new Transport({command:PARK_EDITOR,args:["mcp","--work",join(work,"work"),...(MSSB_DISC ? ["--game",MSSB_DISC] : [])]});
  const call=(name,input={},more)=>callWith(client,{name,arguments:input},more);
  try {
    await client.connect(transport);
    assert.equal(client.getServerVersion().name,"mssb-park-editor");
    assert.match(client.getInstructions(),/list_parks/);
    const {tools}=await client.listTools();
    assert.equal(tools.length,16);
    const read=async(name,input)=>{const r=await call(name,input);assert.ok(!r.isError,r.content[0].text);
      assert.deepEqual(JSON.parse(r.content[0].text),r.structuredContent);return r;};
    assert.equal((await read("list_parks")).structuredContent.parks.length,7);
    await read("start_design",{design:"Client",park:"dk-jungle"});
    // Many at once.
    const ids=(await read("list_surfaces",{park:"dk-jungle"})).structuredContent.surfaces.filter(s=>s.kind==="repeats").map(s=>s.id);
    await Promise.all(ids.map(surface=>read("set_surface",{design:"Client",surface,colour:"#334455"})));
    assert.equal((await read("show_design",{design:"Client"})).structuredContent.changed_surfaces.length,ids.length);
    const flat=await read("look_at_surface",{design:"Client",surface:"dk-grass"});
    assert.ok(flat.content[1].type==="image" && Buffer.from(flat.content[1].data,"base64").readUInt16BE(0)===0xffd8);
    const wrong=await call("look",{park:"moon"});
    assert.ok(wrong.isError && wrong.content[0].text.includes("yoshi-park"));
    await assert.rejects(()=>call("no_such_tool"),/Unknown tool/);
    if (MSSB_DISC) {
      const steps=[];
      const sheet=await call("look",{design:"Client",camera:"all"},{onprogress:p=>steps.push(p)});
      assert.equal(sheet.content[1].mimeType,"image/jpeg");
      assert.ok(JSON.stringify(sheet).length<1e6,"small enough for every client");
      assert.ok(steps.length && steps.every((p,i)=>!i || p.progress>steps[i-1].progress),"progress goes up");
      if (/\.iso$/i.test(MSSB_DISC)) {
        // Cancel a copy of the game while it is written. Nothing may stay.
        await read("set_wall",{design:"Client",example:"Higher bank"});
        const stop=new AbortController();
        const copy=call("build_private_copy",{design:"Client",person_agreed:true},{signal:stop.signal,onprogress:p=>{if (p.progress>0.15) stop.abort();}});
        await assert.rejects(copy);
        for (let i=0;i<100 && (await readdir(join(work,"work","copies"))).length;i++) await new Promise(r=>setTimeout(r,100));
        assert.deepEqual(await readdir(join(work,"work","copies")),[]);
        await read("show_design",{design:"Client"});
      }
    }
    assert.deepEqual(stray,[]);
    console.log(title,"ok, protocol",client.getNegotiatedProtocolVersion?.() ?? transport.protocolVersion ?? "older");
  } finally {await client.close();await rm(work,{recursive:true,force:true});}
}

const modern=(c,params,more)=>c.callTool(params,more),older=(c,params,more)=>c.callTool(params,undefined,more);
await session("current client",now.Client,nowIo.StdioClientTransport,{versionNegotiation:{mode:"auto"}},modern);
await session("1.x client",old.Client,oldIo.StdioClientTransport,{},older);
