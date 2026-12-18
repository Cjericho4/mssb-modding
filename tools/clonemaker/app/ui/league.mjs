export const leagueFormat = "mssb-tournament-team-v2";
export const uuid = /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/;
const color = /^#[0-9a-f]{6}$/i;

export function newId() {
  const bytes = crypto.getRandomValues(new Uint8Array(16));
  bytes[6] = (bytes[6] & 15) | 64;
  bytes[8] = (bytes[8] & 63) | 128;
  return Array.from(bytes, (n,i) => ([4,6,8,10].includes(i) ? "-" : "") + n.toString(16).padStart(2,"0")).join("");
}

export function enroll(team, profile) {
  if (team.league) throw Error("This team already has league IDs.");
  const result = {...team, format:leagueFormat, league:{...profile,teamId:newId()},
    rows:team.rows.map(row=>row.source === null ? row : {...row,playerId:newId()})};
  validateLeague(result);
  return result;
}

export function validateLeague(team) {
  const info = team.league;
  if (team.format !== leagueFormat) {
    if (info !== undefined || team.rows.some(r=>r?.playerId !== undefined || r?.number !== undefined))
      throw Error("League IDs require a version 2 team.");
    return;
  }
  if (!info || Object.keys(info).length !== 6 || Object.values(info).some(v=>typeof v !== "string") ||
      !uuid.test(info.teamId) || !info.displayName?.trim() || info.displayName.length > 64 ||
      /\p{Cc}/u.test(info.displayName) || !/^[A-Z0-9]{2,5}$/.test(info.abbreviation || "") ||
      !/^[a-z0-9_-]{1,32}$/.test(info.uniformId || "") || !color.test(info.primaryColor) || !color.test(info.secondaryColor))
    throw Error("Check the team name, ID, abbreviation, uniform and colors.");
  const used = new Set();
  for (const row of team.rows) {
    if (row?.source === null && row.playerId === undefined && row.number === undefined) continue;
    if (row?.source == null || typeof row.playerId !== "string" || !uuid.test(row.playerId) || used.has(row.playerId))
      throw Error("Use one unique player ID per occupied batting spot.");
    used.add(row.playerId);
    if (row.number !== undefined && (typeof row.number !== "string" || !/^[0-9]{1,3}$/.test(row.number)))
      throw Error("Use one to three digits for the jersey number.");
  }
}

export const kits = ["shared", "home", "away"];

export const jerseySources = [1,2,5,15,29,37,38,39];

export function hasJersey(team, source) {
  return (source === 2 && !!team.dkJerseys) || (team.fittedJerseys || []).includes(source);
}

export function setJersey(team, source, enabled) {
  const selected = new Set(team.fittedJerseys || []);
  if (team.dkJerseys) selected.add(2);
  if (enabled) selected.add(source);
  else selected.delete(source);
  const next = {...team, fittedJerseys:Array.from(selected).sort((a,b)=>a-b)};
  delete next.dkJerseys;
  if (!selected.size) delete next.fittedJerseys;
  validateUniforms(next);
  return next;
}

export function validateUniforms(team) {
  if (team.dkJerseys !== undefined && typeof team.dkJerseys !== "boolean")
    throw Error("Check the DK jersey setting.");
  if (team.fittedJerseys !== undefined && !Array.isArray(team.fittedJerseys))
    throw Error("Choose a list of characters for fitted jerseys.");
  const sources = [...(team.fittedJerseys || [])];
  if (team.dkJerseys) sources.push(2);
  if (new Set(sources).size !== sources.length || sources.some(s=>!jerseySources.includes(s)))
    throw Error("Choose each supported character only once.");
  for (const source of sources) {
    if (!team.league || team.rows.some(r => r.source === source && Object.keys(r.textures || {}).length) ||
        (Array.isArray(team.uniforms) && team.uniforms.some(u => u.source === source)))
      throw Error("Fitted jerseys require a league team without painted textures for the same character.");
  }
  if (team.uniforms === undefined) return;
  if (!team.league || !Array.isArray(team.uniforms)) throw Error("Uniforms need a league team.");
  const used = new Set();
  for (const item of team.uniforms) {
    if (!item || !kits.includes(item.kit) || !Number.isInteger(item.source) ||
        item.source < 0 || item.source >= 54 || Object.keys(item).length !== 3 ||
        !Object.keys(item.textures || {}).length) throw Error("Check the uniform, character and painted textures.");
    const key = item.kit + ":" + item.source;
    if (used.has(key)) throw Error("Use one folder per uniform and character.");
    used.add(key);
  }
}

export function updateUniform(team, kit, source, textures) {
  const uniforms = (team.uniforms || []).filter(u => u.kit !== kit || u.source !== source);
  if (textures) uniforms.push({kit,source,textures});
  const updated = {...team,uniforms};
  validateUniforms(updated);
  return updated;
}

export const nativeGameFormat = "mssb-native-game-v1";
export const leagueGameFormat = "mssb-league-game-v1";

export function playerBuildMode(doc) {
  const digest = value => typeof value === "string" && /^[a-f0-9]{64}$/.test(value);
  if (digest(doc?.broadcastSha256)) {
    if (doc.format === leagueGameFormat && doc.nativeSha256 === undefined) return "standard";
    if (doc.format === nativeGameFormat && digest(doc.nativeSha256)) return "native";
  }
  throw Error("Select Players.league.json from the organizer.");
}

export function nativeArtwork(team, row, side) {
  if (Object.keys(row.textures || {}).length) return "Player artwork";
  const has = kit => team.uniforms?.some(u => u.source === row.source && u.kit === kit);
  if (has(side.toLowerCase())) return side + " uniform";
  return has("shared") ? "Team uniform" : "";
}

export function nativeDraftIssue(away, home, names, sources) {
  for (const [side, team] of [["Away", away], ["Home", home]]) {
    for (const [i, row] of team.rows.entries()) {
      const spot = side + " batter " + (i + 1);
      if (!nativeArtwork(team, row, side) && !sources.includes(row.source))
        return spot + " uses " + names.get(row.source) + ". Add painted textures for this side or use a fitted character. Fitted jerseys support " + sources.map(id => names.get(id)).join(", ") + ". You can still build for Fast Reset.";
      if (!row.number) return "Add a jersey number for " + spot + " in League setup.";
    }
  }
  return "";
}
