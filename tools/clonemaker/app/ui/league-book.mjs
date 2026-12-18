import {leagueFormat, newId, uuid, validateLeague, validateUniforms} from "./league.mjs";
import {captainSlots} from "./rio-roster.mjs";

export const bookFormat = "mssb-league-season-v1";
const digest = /^[a-f0-9]{64}$/;
const count = x => Number.isSafeInteger(x) && x >= 0 && x <= 65535;
const text = s => typeof s === "string" && s.trim() && s.length <= 64 && !/\p{Cc}/u.test(s);
const fields = ["ab", "hits", "hr", "rbi", "walks", "outs", "strikeouts"];
function check(ok, message) {
  if (!ok) throw Error(message);
}

export const club = (book, id) => book.teams.find(t => t.league.teamId === id);
export function createSeason(name) {
  return validateBook({format:bookFormat, id:newId(), name:name.trim(), teams:[], games:[]});
}

function validateResult(r) {
  check(/^\d{1,10}$/.test(r.gameId) && (r.nativeDraft === true
    ? r.hudSha256 === undefined && r.isoSha256 === undefined
    : digest.test(r.hudSha256) && digest.test(r.isoSha256)) && count(r.away) && count(r.home), "Invalid game result.");
  check(Array.isArray(r.lines) && r.lines.length === 18 &&
    new Set(r.lines.map(p => p.id)).size === 18 &&
    r.lines.every(p => uuid.test(p.id) && text(p.name) && /^\d{0,3}$/.test(p.number) &&
      fields.every(key => count(p[key])) && p.hr <= p.hits && p.hits <= p.ab),
    "Check the 18 individual player lines.");
}

export function validateBook(book) {
  check(book?.format === bookFormat && uuid.test(book.id) && text(book.name) &&
    Array.isArray(book.teams) && Array.isArray(book.games), "Choose a valid season with a name.");
  const players = new Set(), teams = new Set(), codes = new Set();
  for (const t of book.teams) {
    check(t.format === leagueFormat && t.rows?.length === 9, "Use League setup on this team first.");
    validateLeague(t);
    validateUniforms(t);
    const {teamId, abbreviation} = t.league;
    check(!teams.has(teamId) && !codes.has(abbreviation), "Give each club a different ID and abbreviation.");
    teams.add(teamId);
    codes.add(abbreviation);
    for (const row of t.rows) {
      if (row.source === null) continue;
      check(!players.has(row.playerId), "This player already belongs to another club. Use Trade instead.");
      players.add(row.playerId);
      check(!row.captain || captainSlots.has(row.source), "Choose an eligible captain before this trade.");
    }
  }
  const ids = new Set(), results = new Set();
  for (const g of book.games) {
    check(uuid.test(g.id) && !ids.has(g.id) && text(g.round) && g.away !== g.home &&
      teams.has(g.away) && teams.has(g.home), "Choose two different clubs and enter a round.");
    ids.add(g.id);
    if (g.result !== undefined) {
      validateResult(g.result);
      check(!results.has(g.result.gameId), "This Rio game is already in the season.");
      results.add(g.result.gameId);
    }
  }
  return book;
}

export function saveClub(book, team) {
  const old = club(book, team.league?.teamId);
  const teams = old ? book.teams.map(t => t === old ? team : t) : [...book.teams, team];
  return validateBook({...book, teams});
}

export function trade(book, from, index, to, target) {
  const a = club(book, from), b = club(book, to);
  const left = a?.rows[index], right = b?.rows[target];
  check(a !== b && left && right && left.source !== null, "Select a player and another club.");
  function replace(team, before, after) {
    const row = {...after, pos:before.pos};
    return {...team, rows:team.rows.map(r => r === before ? row : r)};
  }
  const teams = book.teams.map(t => t === a ? replace(a,left,right) : t === b ? replace(b,right,left) : t);
  for (const t of teams) check(t.rows.filter(r=>r.captain).length <= 1,
    "This would give a team two captains. Change the captain in the editor first.");
  return validateBook({...book, teams});
}

export function schedule(book, away, home, round) {
  return validateBook({...book, games:[...book.games, {id:newId(),away,home,round:round.trim()}]});
}

// Rio 2.2.0 MSB_StatTracker.h, cCharIdToCharName. These are assigned slots.
const slotNames = ["Mario","Luigi","DK","Diddy","Peach","Daisy","Yoshi","Baby Mario","Baby Luigi",
  "Bowser","Wario","Waluigi","Koopa(G)","Toad(R)","Boo","Toadette","Shy Guy(R)","Birdo","Monty",
  "Bowser Jr","Paratroopa(R)","Pianta(B)","Pianta(R)","Pianta(Y)","Noki(B)","Noki(R)","Noki(G)",
  "Bro(H)","Toadsworth","Toad(B)","Toad(Y)","Toad(G)","Toad(P)","Magikoopa(B)","Magikoopa(R)",
  "Magikoopa(G)","Magikoopa(Y)","King Boo","Petey","Dixie","Goomba","Paragoomba","Koopa(R)",
  "Paratroopa(G)","Shy Guy(B)","Shy Guy(Y)","Shy Guy(G)","Shy Guy(Bk)","Dry Bones(Gy)",
  "Dry Bones(G)","Dry Bones(R)","Dry Bones(B)","Bro(F)","Bro(B)"];

function nativeLineup(team, roster, label, hud, report) {
  const available = new Map(roster.players.map(p => [p.playerId, p]));
  return Array.from({length:9}, (_,i) => {
    const key = label+" Roster "+i;
    const player = available.get(hud[key]?.LeaguePlayerID);
    check(player && available.delete(player.playerId) && slotNames[player.sourceCharId] &&
      [hud[key], report["Character Game Stats"][key]].every(row =>
        row?.RosterID === i && row.LeagueTeamID === team.league.teamId &&
        row.LeagueClub === team.league.abbreviation && row.LeaguePlayerID === player.playerId &&
        row.LeaguePlayerName === player.displayName && row.JerseyNumber === player.number &&
        row.LeagueCharID === player.sourceCharId && row.CharID === slotNames[player.sourceCharId]),
      "Check the native draft identity on "+key+".");
    return player;
  });
}

export function recordGame(book, id, files) {
  const game = book.games.find(g => g.id === id);
  check(game && !game.result, "Select an unplayed game.");
  const manifest = files.find(f => ["mssb-matchup-v1","mssb-native-league-v1"].includes(f?.format));
  const final = files.find(f => f?.format === "rio-broadcast-v1");
  const report = files.find(f => f?.["Character Game Stats"]);
  check(files.length === 3 && manifest && final && report,
    "Select the matchup manifest, final Rio snapshot and decoded stat report together.");
  const hud = final.hud;
  const gameId = String(report.GameID).replaceAll(",","");
  const native = manifest.format === "mssb-native-league-v1";
  const sourceMatches = native
    ? report["Loaded from HUD"] === 0 && final.hudSha256 === "" && manifest.teams?.length === 2
    : report["Loaded from HUD"] === 1 && manifest.hudSha256 === final.hudSha256;
  check(final.phase === "frame" && final.gameOver === true && hud &&
    sourceMatches && String(hud.GameID).replaceAll(",","") === gameId &&
    report["Quitter Team"] === "None" &&
    Array.isArray(report.Events) && report.Events.length && hud["Event Num"] === (report.Events.length-1)+"b",
    "The final snapshot, starting HUD or completed game does not match.");
  const lines = [], slots = new Set();
  const reversed = native && hud["Away Roster 0"]?.LeagueTeamID === game.home;
  const away = reversed ? "Home" : "Away", home = reversed ? "Away" : "Home";
  for (const [side, label] of [["away",away],["home",home]]) {
    const team = club(book, game[side]);
    const roster = native ? manifest.teams[side === "home" ? 0 : 1] : manifest[side];
    check(roster.teamId === game[side] && roster.players.length === 9 &&
      hud[label+" Score"] === report[label+" Score"], "Check the clubs, sides and final score.");
    const lineup = native ? nativeLineup(team,roster,label,hud,report) : roster.players;
    for (const [i,p] of lineup.entries()) {
      const key = label+" Roster "+i;
      const stats = report["Character Game Stats"][key];
      check(team.rows.some(r=>r.playerId === p.playerId && r.source === p.sourceCharId &&
        (r.number ?? "") === (p.number ?? "")), "This game needs the original rosters. Check player IDs, characters and numbers.");
      if (!native) {
        check(Number.isInteger(p.charId) && slotNames[p.charId] && !slots.has(p.charId) &&
          [hud[key],stats].every(s => s?.RosterID === i && s.CharID === slotNames[p.charId]),
          "Rio and Clone Maker disagree on " + key + ".");
        slots.add(p.charId);
      }
      const bat = stats["Offensive Stats"], arm = stats["Defensive Stats"];
      lines.push({id:p.playerId, name:p.displayName, number:p.number ?? "",
        ab:bat["At Bats"], hits:bat.Hits, hr:bat.Homeruns, rbi:bat.RBI,
        walks:bat["Walks (4 Balls)"], outs:arm["Outs Pitched"], strikeouts:arm.Strikeouts});
    }
  }
  const source = native ? {nativeDraft:true} : {hudSha256:manifest.hudSha256, isoSha256:manifest.isoSha256};
  const result = {gameId, ...source, away:report[away+" Score"], home:report[home+" Score"], lines};
  return validateBook({...book, games:book.games.map(g => g === game ? {...g,result} : g)});
}

export function totals(book) {
  const rows = new Map();
  for (const {result} of book.games) {
    if (!result) continue;
    for (const p of result.lines) {
      const row = rows.get(p.id) || {id:p.id, games:0};
      row.name = p.name;
      row.number = p.number;
      row.games++;
      for (const key of fields) row[key] = (row[key] || 0) + p[key];
      rows.set(p.id,row);
    }
  }
  return Array.from(rows.values()).sort((a,b)=> b.hits-a.hits || b.rbi-a.rbi || a.name.localeCompare(b.name));
}

export function standings(book) {
  const records = new Map(book.teams.map(t => [t.league.teamId, {
    team:t.league, wins:0, losses:0, ties:0, scored:0, allowed:0,
  }]));
  for (const {away,home,result} of book.games) {
    if (!result) continue;
    for (const [id,a,b] of [[away,result.away,result.home],[home,result.home,result.away]]) {
      const row = records.get(id);
      row[a===b ? "ties" : a>b ? "wins" : "losses"]++;
      row.scored += a;
      row.allowed += b;
    }
  }
  return [...records.values()].sort((a,b)=>b.wins-a.wins || a.losses-b.losses ||
    a.team.displayName.localeCompare(b.team.displayName));
}
