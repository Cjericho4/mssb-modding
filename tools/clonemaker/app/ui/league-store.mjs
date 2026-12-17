import {validateBook} from "./league-book.mjs";

export async function openSeasons() {
  const options = await window.__TAURI__.core.invoke("launch_options");
  const name = "MSSB Seasons" + (options?.selftest ? " QA " + options.dir : "");
  const db = await new Promise((resolve,reject) => {
    const request = indexedDB.open(name,1);
    request.onupgradeneeded = () => {
      request.result.createObjectStore("books");
      request.result.createObjectStore("index");
    };
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error);
  });
  function read(store, key) {
    return new Promise((resolve,reject) => {
      const s = db.transaction(store).objectStore(store);
      const r = key ? s.get(key) : s.getAll();
      r.onsuccess = () => resolve(r.result);
      r.onerror = () => reject(r.error);
    });
  }
  return {
    list:async () => (await read("index")).sort((a,b) => b.updated-a.updated),
    get:id => read("books",id),
    close:() => db.close(),
    put(book,revision) {
      validateBook(book);
      return new Promise((resolve,reject) => {
        const tx = db.transaction(["books","index"],"readwrite");
        const index = tx.objectStore("index");
        const current = index.get(book.id);
        let conflict = false;
        current.onsuccess = () => {
          if ((current.result?.revision ?? 0) !== revision) {
            conflict = true;
            tx.abort();
            return;
          }
          index.put({id:book.id,name:book.name,updated:Date.now(),revision:revision+1}, book.id);
          tx.objectStore("books").put({book,revision:revision+1},book.id);
        };
        tx.oncomplete = () => resolve(revision+1);
        tx.onabort = () => reject(conflict ? Error("A newer season is saved. Reopen Leagues before editing.") :
          tx.error || Error("Storage is full. Back up this season before continuing."));
      });
    }
  };
}
