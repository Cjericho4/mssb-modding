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

export class Closed extends Error {}

/** A request. `data` is JSON, or a file's bytes with its name. */
export async function ask(what,data={},name="",signal) {
  const body=data instanceof ArrayBuffer || data instanceof Blob ? data : JSON.stringify(data);
  const go=()=>fetch("/api/"+what,{method:"POST",headers:{"x-key":key,"x-name":encodeURIComponent(name)},body,signal});
  let r;
  try {r=await go();} catch (e) {
    if (signal?.aborted) throw e;
    // A connection that had been idle may just have ended. Once more, then the program is gone.
    try {r=await go();} catch {throw new Closed("Uniform Maker has closed. Open it again to go on. Your design is kept.");}
  }
  if (r.status===403) throw new Closed("This page is from an earlier start. Open Uniform Maker again.");
  if (!r.ok) throw Error((await r.json().catch(()=>({}))).error || "Something went wrong.");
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
export function say(text,bad=false) {
  const t=$("toast");
  t.textContent=text;t.className=bad ? "toast bad" : "toast";t.hidden=false;
  clearTimeout(gone);gone=setTimeout(()=>t.hidden=true,bad ? 9000 : 4500);
}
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
