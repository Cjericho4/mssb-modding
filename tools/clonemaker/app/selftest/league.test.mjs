import test from "node:test";
import assert from "node:assert/strict";
import {enroll,validateLeague,newId,nativeArtwork,nativeDraftIssue,playerBuildMode} from "../ui/league.mjs";
import {moveBatter,swapFieldPosition} from "../ui/rio-roster.mjs";

const profile = {displayName:"North",abbreviation:"NOR",uniformId:"home",primaryColor:"#112233",secondaryColor:"#ffffff"};
const team = () => ({format:"mssb-tournament-team-v1",player:"Lobby",rows:Array.from({length:9},
  (_,i)=>({source:i === 8 ? null : 2, pos:i, star:false, captain:i===0}))});

test("IDs follow each DK through edits, serialization and reorder",()=>{
  const legacy = team();
  const saved = enroll(legacy,profile);
  assert.equal(legacy.league, undefined);
  assert.equal(saved.rows[8].playerId,undefined);
  const id = saved.rows[1].playerId;
  saved.rows[1].number="07";
  saved.rows[1].label="New name";
  saved.rows[1].source=1;
  moveBatter(saved,1,5);
  swapFieldPosition(saved,5,7);
  const loaded = JSON.parse(JSON.stringify(saved));
  validateLeague(loaded);
  assert.equal(loaded.rows[5].playerId,id);
  assert.equal(loaded.rows[5].number,"07");
  assert.equal(loaded.league.teamId,saved.league.teamId);
  assert.throws(()=>enroll(loaded,profile));
});

test("reject collisions, vacant identities and malformed profiles",()=>{
  const saved = enroll(team(),profile);
  for (const edit of [
    t=>t.rows[1].playerId=t.rows[0].playerId,
    t=>t.rows[8].playerId=newId(),
    t=>t.rows[0].number="2222",
    t=>t.league.uniformId="../file",
    t=>t.format="mssb-tournament-team-v1",
    t=>t.league.teamId="not-a-uuid"
  ]) {
    const changed = structuredClone(saved);
    edit(changed);
    assert.throws(()=>validateLeague(changed));
  }
});

test("uniform folders belong to the team and survive lineup changes",async()=>{
  const {updateUniform,validateUniforms} = await import("../ui/league.mjs");
  const club=enroll(team(),profile);
  const first=updateUniform(club,"home",2,{"kit.png":"red"});
  const both=updateUniform(first,"away",2,{"kit.png":"blue"});
  const updated=updateUniform(both,"home",2,{"kit.png":"yellow"});
  assert.equal(updated.uniforms.length,2);
  assert.equal(updated.uniforms[0].textures["kit.png"],"blue");
  assert.equal(first.uniforms[0].textures["kit.png"],"red");
  moveBatter(updated,1,5);
  assert.equal(updated.rows[5].textures,undefined);
  assert.equal(updateUniform(updated,"home",2,null).uniforms.length,1);
  assert.throws(()=>validateUniforms({...updated,uniforms:[...updated.uniforms,...updated.uniforms]}));
  assert.throws(()=>updateUniform(team(),"home",2,{"kit.png":"test"}));
});

test("fitted jerseys apply only to unpainted league DKs",async()=>{
  const {validateUniforms,updateUniform}=await import("../ui/league.mjs");
  const club={...enroll(team(),profile),dkJerseys:true};
  club.rows[2].number="07";
  moveBatter(club,2,5);
  const saved=JSON.parse(JSON.stringify(club));
  validateUniforms(saved);
  assert.equal(saved.rows[5].number,"07");
  assert.throws(()=>validateUniforms({...team(),dkJerseys:true}));
  assert.throws(()=>validateUniforms({...saved,dkJerseys:"false"}));
  assert.throws(()=>updateUniform(saved,"shared",2,{"kit.png":"red"}));
  assert.equal(updateUniform(saved,"home",1,{"kit.png":"red"}).dkJerseys,true);
  saved.rows[1].textures={"kit.png":"blue"};
  assert.throws(()=>validateUniforms(saved));
});

test("mixed league kits preserve existing DKs and leave other players independent",async()=>{
  const {hasJersey, setJersey, validateUniforms, jerseySources} = await import("../ui/league.mjs");
  const original={...enroll(team(),profile),dkJerseys:true};
  original.rows[4].source=29;
  let club=original;
  for (const id of [1,5,15,29,37,38,39]) club=setJersey(club,id,true);
  const copy=JSON.parse(JSON.stringify(club));
  assert.deepEqual(copy.fittedJerseys, jerseySources);
  assert.equal(hasJersey(copy,2),true);
  assert.equal(hasJersey(copy,14),false);
  assert.equal(hasJersey(original,29),false);
  assert.throws(()=>setJersey(copy,14,true));
  assert.throws(()=>validateUniforms({...copy,dkJerseys:true}));
  const painted=setJersey(copy,29,false);
  painted.rows[4].textures={"kit.png":"x"};
  validateUniforms(painted);
  assert.throws(()=>setJersey(painted,29,true));
  assert.ok(hasJersey(painted,2));
});

test("organizer can include a native draft only for numbered, compatible picks on both teams",()=>{
  const names = new Map([[2,"DK"],[38,"Petey"],[1,"Luigi"]]);
  const sources = [2,38];
  const club = () => ({rows:Array.from({length:9},(_,i)=>({source:i%2 ? 38 : 2,number:"00"}))});
  const away = club(), home = club();
  assert.equal(nativeDraftIssue(away,home,names,sources),"");
  home.rows[8].source=1;
  assert.match(nativeDraftIssue(away,home,names,sources),/Home batter 9.*Luigi.*Fast Reset/);
  home.uniforms = [{kit:"away",source:1,textures:{"t00.png":"png"}}];
  assert.match(nativeDraftIssue(away,home,names,sources),/Home batter 9/);
  home.uniforms[0].kit="home";
  assert.equal(nativeDraftIssue(away,home,names,sources),"");
  assert.equal(nativeArtwork(home,home.rows[8],"Home"), "Home uniform");
  home.uniforms[0].kit="shared";
  assert.equal(nativeArtwork(home,home.rows[8],"Home"), "Team uniform");
  home.rows[8].textures={"t00.png":"png"};
  assert.equal(nativeArtwork(home,home.rows[8],"Home"), "Player artwork");
  home.uniforms=[];
  assert.equal(nativeDraftIssue(away,home,names,sources),"");
  delete away.rows[3].number;
  assert.match(nativeDraftIssue(away,home,names,sources),/number.*Away batter 4/);
});

test("player file must specify a consistent build and verification mode",()=>{
  const standard = {format:"mssb-league-game-v1",broadcastSha256:"a".repeat(64)};
  const native = {...standard,format:"mssb-native-game-v1",nativeSha256:"0".repeat(64)};
  assert.equal(playerBuildMode(standard),"standard");
  assert.equal(playerBuildMode(native),"native");
  for (const doc of [null,{...native,nativeSha256:undefined},{...native,nativeSha256:"Z".repeat(64)},
    {...native,format:standard.format},{...native,broadcastSha256:""}])
    assert.throws(()=>playerBuildMode(doc),/Players.league.json/);
});
