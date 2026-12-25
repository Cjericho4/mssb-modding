"""Local desktop interface for Park Editor's offline studies."""
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from queue import Empty, Queue
import sys
import tkinter as tk
from tkinter import filedialog, messagebox, ttk

import wall_editor
import workshop as w

CUSTOM = "Saved field layout…"
DEFAULT = "Green Monster"


class Window:
    def __init__(self, root):
        self.root = root
        self.pool = ThreadPoolExecutor(max_workers=1)
        self.status = tk.StringVar(value="Choose your original game, then a park and a point on its wall.")
        self.mode = tk.StringVar(value=DEFAULT)
        self.city = tk.BooleanVar(value=True)
        self.wall_city = tk.BooleanVar(value=False)
        self.files = {key: tk.StringVar() for key in ("iso", "design", "out", "own", "peer", "hazard")}
        self.busy = False
        self.controls = []
        root.title("Park Editor   /   Offline workshop")
        root.protocol("WM_DELETE_WINDOW", self.close)
        root.minsize(1130, 820)
        banner = tk.Frame(root, bg="#113352", padx=24, pady=8)
        banner.pack(fill="x")
        tk.Label(banner, text="PARK EDITOR     /     PRIVATE TEST", bg="#113352", fg="#83e2c2",
                 font=("Helvetica", 10, "bold")).pack(anchor="w")
        tk.Label(banner, text="Offline workshop", bg="#113352", fg="white",
                 font=("Helvetica", 20, "bold")).pack(anchor="w")
        self.tabs = ttk.Notebook(root)
        self.tabs.pack(fill="both", expand=True, padx=20, pady=(8, 4))
        edit = self.tab("Park and wall")
        self.path(edit, 0, "Original USA ISO", "iso", "iso")
        self.editor = wall_editor.WallEditor(edit, lambda: self.files["iso"].get(), self.job, self.status.set)
        self.editor.grid(row=1, column=0, columnspan=3, sticky="nsew", pady=(6, 6))
        self.path(edit, 2, "Save inside", "out", "dir")
        self.wall_city_box = ttk.Checkbutton(edit, variable=self.wall_city,
                                             text="Mario Stadium only: replace the waterfront with the Chicago skyline")
        self.wall_city_box.grid(row=3, column=0, columnspan=2, sticky="w")
        self.controls.append(self.wall_city_box)
        self.action(edit, 3, "Build private copy", self.build_wall)

        build = self.tab("Park Editor studies")
        self.path(build, 0, "Original USA ISO", "iso", "iso")
        ttk.Label(build, text="Wall layout").grid(row=1, column=0, sticky="w")
        self.menu = ttk.Combobox(build, values=[*w.PRESETS, CUSTOM], state="readonly", textvariable=self.mode)
        self.menu.grid(row=1, column=1, columnspan=2, sticky="ew", pady=6)
        self.menu.bind("<<ComboboxSelected>>", self.select)
        self.path(build, 2, "Saved study", "design", "json")
        city = ttk.Checkbutton(build, text="Replace the waterfront with the Chicago skyline", variable=self.city)
        city.grid(row=3, column=1, sticky="w", columnspan=2, pady=5)
        self.controls.append(city)
        self.path(build, 4, "Save inside", "out", "dir")
        self.detail = tk.StringVar()
        ttk.Label(build, textvariable=self.detail, wraplength=590, justify="left").grid(
            row=5, column=0, columnspan=3, sticky="w", pady=9)
        self.action(build, 6, "Build private copy", self.build)
        self.select()

        verify = self.tab("Compare copies")
        self.note(verify, 0, "On each computer, open the folder with Private park.iso. Exchange only the "
                  "Park.check.json files. This compares the game bytes. Check textures and game settings separately.")
        self.path(verify, 1, "My build folder", "own", "dir")
        self.path(verify, 2, "Other check", "peer", "json")
        self.action(verify, 3, "Check my ISO and compare", self.compare)

        hazard = self.tab("Hazard studies")
        self.note(hazard, 0, "Save a hazard study in Park Editor. Check which park and page it needs. "
                  "This check leaves your game and Rio settings unchanged.")
        self.path(hazard, 1, "Saved study", "hazard", "json")
        self.action(hazard, 2, "Check hazard settings", self.hazards)
        self.details = tk.Text(hazard, height=8, width=54, wrap="word", relief="flat", state="disabled",
                               padx=8, pady=6, font=("Helvetica", 12))
        self.details.grid(row=3, column=0, columnspan=2, sticky="nsew", pady=5)
        scroll = ttk.Scrollbar(hazard, command=self.details.yview)
        scroll.grid(row=3, column=2, sticky="nsw", pady=5)
        self.details.configure(yscrollcommand=scroll.set)
        self.bar = ttk.Progressbar(root, mode="indeterminate")
        self.bar.pack(fill="x", padx=22, pady=5)
        ttk.Label(root, textvariable=self.status, wraplength=625).pack(anchor="w", padx=23, pady=3)
        ttk.Label(root, text="Offline only. Keep modified copies out of NetPlay and league games.",
                  foreground="#a43824").pack(anchor="w", padx=23, pady=(1, 14))

    def tab(self, name):
        tab = ttk.Frame(self.tabs, padding=16)
        tab.columnconfigure(1, weight=1)
        self.tabs.add(tab, text=name)
        return tab

    def note(self, tab, row, text):
        ttk.Label(tab, text=text, wraplength=580, justify="left").grid(
            row=row, column=0, columnspan=3, sticky="w", pady=7)

    def action(self, tab, row, name, callback):
        control = ttk.Button(tab, text=name, command=callback)
        control.grid(row=row, column=0, columnspan=3, sticky="e", pady=5)
        self.controls.append(control)

    def path(self, tab, row, label, key, extension):
        def choose():
            if extension == "dir":
                path = filedialog.askdirectory(parent=self.root, mustexist=True)
            else:
                path = filedialog.askopenfilename(parent=self.root, filetypes=[
                    (extension.upper(), "*." + extension), ("All files", "*")])
            if path:
                self.files[key].set(path)
                if key == "iso":
                    self.editor.shapes.clear()
                    self.editor.load_field()
                if key == "design":
                    self.mode.set(CUSTOM)
                    self.select()
        ttk.Label(tab, text=label).grid(row=row, column=0, sticky="w", padx=(0, 12))
        entry = ttk.Entry(tab, textvariable=self.files[key], state="readonly", width=40)
        entry.grid(row=row, column=1, sticky="ew", pady=5)
        button = ttk.Button(tab, text="Choose…", command=choose)
        button.grid(row=row, column=2, padx=(7, 0))
        self.controls.append(button)

    def select(self, event=None):
        if self.mode.get() != CUSTOM:
            self.files["design"].set("")
        hint = {
            DEFAULT: "Raise left field from 4 to 7.5 units.",
            "Angled right": "Raise right field to 6.5 units. Move the bend in by 3 units.",
            "Short center": "Move center field in by 4 units.",
            "Stock wall": "Keep the original wall. Select Chicago to change the scenery.",
            CUSTOM: "Choose a Mario Stadium .park-release.json from Field layout.",
        }
        self.detail.set(hint[self.mode.get()] + " Reserve 1.6 GB for the new folder. Apply artwork separately.")

    def close(self):
        if self.busy:
            messagebox.showinfo("Check in progress", "Wait for verification to finish before closing.")
            return
        self.pool.shutdown(wait=False)
        self.root.destroy()

    def job(self, message, run, finish):
        if self.busy:
            return
        self.busy = True
        self.status.set(message)
        self.bar.start(16)
        self.menu.configure(state="disabled")
        self.editor.lock(True)
        for button in self.controls:
            button.state(["disabled"])
        messages = Queue()
        future = self.pool.submit(run, messages.put)

        def poll():
            try:
                while True:
                    self.status.set(messages.get_nowait())
            except Empty:
                pass
            if not future.done():
                self.root.after(100, poll)
                return
            self.busy = False
            self.bar.stop()
            self.menu.configure(state="readonly")
            self.editor.lock(False)
            for button in self.controls:
                button.state(["!disabled"])
            try:
                finish(future.result())
            except (Exception, SystemExit) as exc:
                self.status.set("Stopped. " + str(exc))
        self.root.after(100, poll)

    def get(self, *keys):
        return tuple(self.files[key].get() for key in keys)

    def build(self):
        iso, design, parent = self.get("iso", "design", "out")
        mode, city = self.mode.get(), self.city.get()
        if not iso or not parent or (mode == CUSTOM and not design):
            self.status.set("Choose your game, a layout and a destination first.")
            return
        name = ("Custom field" if mode == CUSTOM else mode) + (" - Chicago" if city else "")
        folder = Path(parent) / name
        if folder.exists():
            self.status.set("This build already exists. Select a different destination.")
            return

        def complete(result):
            self.files["own"].set(str(folder))
            self.status.set("Verified. Open Private park.iso in Rio and choose Mario Stadium. Folder " + str(folder))

        self.job("Checking inputs…", lambda progress: w.build(
            iso, w.read_small(design) if mode == CUSTOM else w.preset(mode), folder, city, progress), complete)

    def build_wall(self):
        iso, parent = self.get("iso", "out")
        editor, city = self.editor, self.wall_city.get()
        found = w.walls.problems(editor.park, editor.changes)
        if found:
            self.status.set("Stopped. " + found[0])
            return
        if not editor.changes and not city:
            self.status.set("This is the original wall. Change a point first.")
            return
        if not iso or not parent:
            self.status.set("Choose your original game and a folder to save in first.")
            return
        name = "".join(c for c in editor.name if c.isalnum() or c in " -_").strip() or "Wall"
        folder = Path(parent) / ("%s - %s%s" % (editor.park.name, name, " - Chicago" if city else ""))
        if folder.exists():
            self.status.set("This build already exists. Save the design under a new name, or choose a different folder.")
            return
        park, raw = editor.park.name, editor.design()

        def complete(result):
            self.files["own"].set(str(folder))
            self.status.set("Verified. Open Private park.iso in Rio, offline, and choose %s. Folder %s" % (park, folder))

        self.job("Checking inputs…", lambda progress: w.build_walls(iso, raw, folder, city, progress), complete)

    def compare(self):
        folder, peer = self.get("own", "peer")
        if not folder or not peer:
            self.status.set("Choose the local build folder and the second computer's check.")
            return
        self.job("Reading your complete game…", lambda _: w.compare(folder, peer),
                 lambda _: self.status.set("Your ISO matches the other report. This does not verify a live session."))

    def hazards(self):
        def show(text):
            self.details.configure(state="normal")
            self.details.delete("1.0", "end")
            self.details.insert("1.0", text)
            self.details.configure(state="disabled")
        show("")
        try:
            import hazard_plan
            result = hazard_plan.plan(w.read_small(self.files["hazard"].get()))
            counts = ", ".join("{hazard}  {stock} → {planned}".format(**c) for c in result["counts"])
            steps = ["%d. %s" % item for item in enumerate(result["activation"], 1)]
            checks = [item["check"] for item in result["verification"]["checks"]]
            show("\n\n".join(["{parkName}   /   Page {page}".format(**result), counts,
                              *steps, "Before you rely on this setup", *checks, result["pictures"]["note"]]))
            self.status.set("Checked. No game settings changed.")
        except (Exception, SystemExit) as exc:
            self.status.set("Stopped. " + str(exc))


def main():
    if sys.argv[1:] and sys.argv[1] == "--cli":
        del sys.argv[1]
        w.main()
        return
    if sys.platform == "darwin" and tk.TkVersion < 8.6:
        raise SystemExit("Open the bundled Offline Workshop app or use Python with Tk 8.6 or later.")
    root = tk.Tk()
    window = Window(root)
    if sys.argv[1:] == ["--self-test"]:
        root.update_idletasks()
        if window.mode.get() != DEFAULT or len(window.tabs.tabs()) != 4 or not window.editor.park:
            raise RuntimeError("The desktop controls did not initialize.")
        root.after(200, window.close)
    root.mainloop()


if __name__ == "__main__":
    main()
