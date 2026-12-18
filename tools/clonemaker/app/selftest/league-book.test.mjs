import test from "node:test";
import assert from "node:assert/strict";
import {enroll} from "../ui/league.mjs";
import {createSeason,saveClub,recordGame,standings,schedule,trade,totals,validateBook} from "../ui/league-book.mjs";

const hudSha256 = "f".repeat(64);
function team(code) {
  const t = enroll({format:"mssb-tournament-team-v1",player:code,rows:Array.from({length:9},
    (_,pos)=>({source:2,pos,captain:pos===0,star:false,label:code+pos}))},
  {displayName:code,abbreviation:code,uniformId:"road",primaryColor:"#223344",secondaryColor:"#ffaabb"});
  t.rows.forEach((p,i)=>p.number=String(i).padStart(2,"0"));
  return t;
}

function fixture() {
  const a=team("EAS"), h=team("WES");
  const book = schedule(saveClub(saveClub(createSeason("Spring"),a),h),a.league.teamId,h.league.teamId,"Round one");
  const hud = {GameID:"2,004","Event Num":"0b","Home Score":1,"Away Score":0};
  const final = {format:"rio-broadcast-v1",gameOver:true,phase:"frame",hudSha256,hud};
  const stats = {};
  const report = {GameID:"2004", "Loaded from HUD":1, "Quitter Team":"None",Events:[{"Event Num":0}],
    "Home Score":1,"Away Score":0,"Character Game Stats":stats};
  const manifest = {format:"mssb-matchup-v1",hudSha256,isoSha256:"a".repeat(64)};
  const slots = ["Mario","Luigi","DK","Diddy","Peach","Daisy","Yoshi","Baby Mario","Baby Luigi",
    "Bowser","Wario","Waluigi","Koopa(G)","Toad(R)","Boo","Toadette","Shy Guy(R)","Birdo"];
  for (const [team,label,offset] of [[a,"Away",0],[h,"Home",9]]) {
    const players = team.rows.map((r,i)=>{
      const key = label+" Roster "+i;
      const charId = offset+i;
      hud[key]={RosterID:i,CharID:slots[charId]};
      stats[key]={...hud[key],"Offensive Stats":{"At Bats":1,Hits:i===0?1:0,Homeruns:0,RBI:0,"Walks (4 Balls)":0},
        "Defensive Stats":{"Outs Pitched":0,Strikeouts:0}};
      return {playerId:r.playerId,number:r.number,displayName:r.label,sourceCharId:2,charId};
    });
    manifest[label.toLowerCase()]={teamId:team.league.teamId,players};
  }
  return {book,id:book.games[0].id,files:[manifest,final,report],a,h};
}

test("18 copies of one source keep distinct stats across a trade and a restore",()=>{
  const {book,id,files,a,h}=fixture();
  const scored = recordGame(book,id,files);
  const saved = JSON.stringify(scored);
  const moved = trade(scored,a.league.teamId,1,h.league.teamId,2);
  assert.equal(moved.teams[1].rows[2].playerId,a.rows[1].playerId);
  assert.equal(moved.teams[1].rows[2].pos,2);
  assert.equal(moved.teams[1].rows[2].number,"01");
  assert.deepEqual(totals(moved),totals(validateBook(JSON.parse(saved))));
  assert.equal(totals(moved).length,18);
  assert.equal(totals(moved).find(r=>r.id===a.rows[0].playerId).hits,1);
  assert.equal(totals(moved).find(r=>r.id===a.rows[1].playerId).hits,0);
  assert.equal(JSON.stringify(scored),saved);
  assert.equal(standings(moved)[0].team.teamId,h.league.teamId);
  assert.equal(book.games[0].result,undefined);
});

test("a second game adds totals once and counts a tie",()=>{
  const {book,id,files,a,h}=fixture();
  const next = schedule(recordGame(book,id,files),a.league.teamId,h.league.teamId,"Rematch");
  const gid=next.games[1].id;
  assert.throws(()=>recordGame(next,gid,files),/already/);
  files[1].hud.GameID=files[2].GameID="2005";
  files[1].hud["Home Score"]=files[2]["Home Score"]=0;
  const result=recordGame(next,gid,files);
  assert.equal(standings(result)[0].ties,1);
  assert.equal(totals(result)[0].hits,2);
  assert.equal(totals(result)[0].games,2);
});

test("reject stale games, missing players, mismatched slots and malformed numbers",()=>{
  for (const change of [
    ([m])=>m.hudSha256="0".repeat(64),
    ([m])=>m.away.players.reverse(),
    ([m])=>m.home.players[0].charId=1,
    ([m])=>m.home.players[0].number="31",
    ([,f])=>f.hud.GameID="2005",
    ([,f])=>f.hud["Away Roster 0"].CharID="DK",
    ([,f])=>f.gameOver=false,
    ([,,r])=>r["Home Score"]=0,
    ([,,r])=>r["Quitter Team"]="Home",
    ([,,r])=>r["Character Game Stats"]["Home Roster 3"].RosterID=9,
    ([,,r])=>r["Character Game Stats"]["Home Roster 3"]["Offensive Stats"].Hits=-1,
    ([,,r])=>delete r["Character Game Stats"]["Away Roster 6"],
  ]) {
    const {book,id,files}=fixture();
    change(files);
    assert.throws(()=>recordGame(book,id,files));
  }
});

test("one-way transfers, duplicate signings and incompatible kits",()=>{
  const {book,a,h}=fixture();
  const from=a.league.teamId,to=h.league.teamId;
  assert.throws(()=>schedule(book,from,from,"Round 2"));
  assert.throws(()=>trade(book,from,0,to,1),/captains/);
  const extra=team("NOR");
  extra.rows[0].playerId=a.rows[0].playerId;
  assert.throws(()=>saveClub(book,extra),/already/);
  a.rows[1].textures={"test.png":"fixture"};
  h.fittedJerseys=[2];
  assert.throws(()=>trade(book,from,1,to,2),/painted/);
  delete h.fittedJerseys;
  h.rows[2]={source:null,pos:2,captain:false,star:false};
  const moved=trade(book,from,1,to,2);
  assert.equal(moved.teams[0].rows[1].source,null);
  assert.deepEqual(moved.teams[1].rows[2].textures,a.rows[1].textures);
});

test("native draft binds both clubs after reversing sides and batting order",()=>{
  const {book,id,files:[doc,final,report]} = fixture();
  const manifest = {format:"mssb-native-league-v1",teams:[doc.home,doc.away]};
  final.hudSha256 = "";
  report["Loaded from HUD"] = 0;
  for (const [side,roster] of [["Home",doc.away],["Away",doc.home]]) {
    roster.players.slice().reverse().forEach((p,i)=>{
      const key=side+" Roster "+i;
      const meta={LeagueTeamID:roster.teamId,LeaguePlayerID:p.playerId,LeagueCharID:2,
        LeaguePlayerName:p.displayName,JerseyNumber:p.number,CharID:"DK",
        LeagueClub:side==="Home"?"EAS":"WES"};
      Object.assign(final.hud[key],meta);
      Object.assign(report["Character Game Stats"][key],meta);
    });
  }
  const save=()=>recordGame(book,id,[manifest,final,report]);
  const saved=save();
  assert.equal(saved.games[0].result.away,1);
  assert.equal(totals(saved).length,18);
  assert.equal(totals(saved).find(p=>p.id===doc.home.players[8].playerId).hits,1);
  assert.equal(totals(saved).find(p=>p.id===doc.home.players[0].playerId).hits,0);
  const row=report["Character Game Stats"]["Away Roster 0"];
  row.LeaguePlayerID=doc.away.players[8].playerId;
  assert.throws(save,/native draft identity/);
  row.LeaguePlayerID=doc.home.players[8].playerId;
  report["Loaded from HUD"]=1;
  assert.throws(save,/completed game/);
});
