// Talks to the program behind the page.
const key=location.hash.slice(1) || sessionStorage.getItem("key") || "";
if (key) {sessionStorage.setItem("key",key);history.replaceState(null,"",location.pathname);}
export const $=id=>document.getElementById(id);

export function el(tag,set={},...kids) {
  const e=document.createElement(tag);
  for (const [k,v] of Object.entries(set)) {
    if (k in e) e[k]=v; else e.setAttribute(k,v);
  }
  e.append(...kids.filter(k=>k || k===0));
  return e;
}

/** One of the drawings at the top of index.html. */
export function icon(name,more="") {
  const e=el("span");e.innerHTML=`<svg class="i ${more}" aria-hidden="true"><use href="#i-${name}"/></svg>`;return e.firstChild;
}

export class Closed extends Error {}

/** A thin line at the top while something the person asked for takes longer than a moment. */
const QUIET=new Set(["wait","card","find","preview","pictures","model","advice","remember","characters"]);let loud=0,soon;
function working(on) {
  loud+=on ? 1 : -1;clearTimeout(soon);
  if (loud) soon=setTimeout(()=>$("busy").classList.add("on"),120); else $("busy").classList.remove("on");
}

/** A request. `data` is JSON, or a file's bytes with its name. */
export async function ask(what,...rest) {
  if (QUIET.has(what)) return request(what,...rest);
  working(true);
  try {return await request(what,...rest);} finally {working(false);}
}
/** After Quit nothing is asked any more, and whatever was on its way is forgotten. */
let over=false;
export const stop=()=>over=true,never=()=>new Promise(()=>{});
async function request(what,data={},name="",signal) {
  if (over) return never();
  const body=data instanceof ArrayBuffer || data instanceof Blob ? data : JSON.stringify(data);
  const go=()=>fetch("/api/"+what,{method:"POST",headers:{"x-key":key,"x-name":encodeURIComponent(name)},body,signal});
  let r;
  try {r=await go();} catch (e) {
    if (over) return never();
    if (signal?.aborted) throw e;
    // A connection that had been idle may just have ended. Once more, then the program is gone.
    try {r=await go();} catch {if (over) return never();throw new Closed("Uniform Maker has closed. Open it again to go on. Your design is kept.");}
  }
  if (over && what!=="quit") return never();
  if (r.status===403) throw new Closed("This page is from an earlier start. Open Uniform Maker again.");
  if (!r.ok) throw Error((await r.json().catch(()=>({}))).error || "That did not work. Try it once more.");
  return r.headers.get("content-type")==="application/json" && what!=="save" ? r.json() : r.arrayBuffer();
}

/** Bytes with a JSON head, as the program packs pictures and models. */
export async function parcel(what,data,signal) {
  const all=await ask(what,data,"",signal),size=new DataView(all).getUint32(0,true);
  return {head:JSON.parse(new TextDecoder().decode(new Uint8Array(all,4,size))),data:all,from:4+size};
}

export function paint(canvas,width,height,buffer,at) {
  if (canvas.width!==width || canvas.height!==height) {canvas.width=width;canvas.height=height;}
  // In normal memory: with a hundred of these, a graphics card that restarts would empty the whole wall.
  canvas.getContext("2d",{willReadFrequently:true}).putImageData(new ImageData(new Uint8ClampedArray(buffer,at,width*height*4),width,height),0,0);
}

let gone;
/** `hint`: nothing was done, this only says what comes first. It goes away as soon as that happened (see `hush`). */
export function say(text,bad=false,hint=false) {
  const t=$("toast");
  t.replaceChildren(...hint ? [] : [icon(bad ? "warn" : "check")],el("span",{textContent:text}));t.dataset.hint=hint ? "1" : "";t.className=bad ? "toast bad" : "toast";t.hidden=false;
  clearTimeout(gone);gone=setTimeout(()=>t.hidden=true,bad ? 12000 : 7000);
}
export const hush=()=>{if ($("toast").dataset.hint) $("toast").hidden=true;};
export const trouble=e=>{
  if (e instanceof Closed) {
    const d=$("dialog");
    if (d.dataset.closed) return;
    d.dataset.closed="1";
    d.replaceChildren(el("header",{},el("h2",{textContent:"Uniform Maker has stopped"})),el("div",{className:"in"},el("p",{textContent:e.message})));
    if (!d.open) d.showModal();
  } else if (e?.name!=="AbortError") say(e.message,true);
};
/** Run a click's work and say what went wrong. */
export const act=f=>async(...a)=>{try {return await f(...a);} catch (e) {trouble(e);}};

export function save(bytes,name,type="application/octet-stream") {
  const a=el("a",{href:URL.createObjectURL(new Blob([bytes],{type})),download:name});
  a.click();setTimeout(()=>URL.revokeObjectURL(a.href),60000);
}
