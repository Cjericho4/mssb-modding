"""The wall editor inside the Offline Workshop: pick a park, see its wall from above and from home plate, and change it."""
from contextlib import closing
from hashlib import sha256
import math
from pathlib import Path
import tkinter as tk
from tkinter import filedialog, ttk

import geometry as g
import walls

ORIGINAL = "Original wall"
AREAS = {"This point": None, "Left field": (-90, -15), "Center field": (-15, 15), "Right field": (15, 90),
         "The whole wall": (-90, 90)}
GROUND_COLOURS = {1: "#8cc67d", 6: "#d3a673", 9: "#a9b45c", 10: "#79a9e0", 7: "#5c4a78", 8: "#3f3357", 4: "#f0d040"}
INK, STOCK, NEW, PICKED, SKY = "#1d2a35", "#5d6b78", "#c0392b", "#0b63ce", "#eef3f8"
VIEW = 720, 330          # the view from above
FRONT = 720, 170         # the view from home plate


def field_shapes(stock):
    """The solid park from above, as (colour, corners) with the highest surfaces last."""
    rows = []
    for _, corners, kind in g.Stadium(stock).collision.triangles():
        colour = GROUND_COLOURS.get(kind & 0x7F, "#c9ced4")
        if max(abs(v[0]) for v in corners) < 95 and max(v[2] for v in corners) < 130:
            rows.append((-max(v[1] for v in corners), colour, [(v[0], v[2]) for v in corners]))
    rows.sort(key=lambda row: row[0])
    return [(colour, corners) for _, colour, corners in rows]


class WallEditor(ttk.Frame):
    """Holds one park and its changes. `say` shows a message, `job` runs slow work, `iso` returns the game's path."""

    def __init__(self, parent, iso, job, say):
        super().__init__(parent)
        self.iso, self.job, self.say = iso, job, say
        self.parks = walls.parks()
        self.names = {p.name if p.editable else p.name + " (cannot be edited)": p for p in self.parks.values()}
        self.park, self.changes, self.name, self.shapes, self.checked = None, {}, ORIGINAL, {}, None
        self.busy = self.drawing = False
        self.columnconfigure(0, weight=1)

        top = ttk.Frame(self)
        top.grid(row=0, column=0, columnspan=2, sticky="ew", pady=(0, 6))
        self.park_name, self.start = tk.StringVar(), tk.StringVar(value=ORIGINAL)
        ttk.Label(top, text="Park").pack(side="left")
        self.park_box = ttk.Combobox(top, values=list(self.names), textvariable=self.park_name, state="readonly", width=32)
        self.park_box.pack(side="left", padx=(6, 16))
        self.park_box.bind("<<ComboboxSelected>>", lambda _: self.choose(self.names[self.park_name.get()]))
        ttk.Label(top, text="Start from").pack(side="left")
        self.start_box = ttk.Combobox(top, textvariable=self.start, state="readonly", width=24)
        self.start_box.pack(side="left", padx=6)
        self.start_box.bind("<<ComboboxSelected>>", lambda _: self.begin(self.start.get()))
        self.open_button = ttk.Button(top, text="Open design…", command=self.open)
        self.open_button.pack(side="left", padx=(10, 4))
        self.save_button = ttk.Button(top, text="Save design…", command=self.save)
        self.save_button.pack(side="left")

        views = ttk.Frame(self)
        views.grid(row=1, column=0, sticky="nsew")
        ttk.Label(views, text="From above. Home plate is at the bottom.").pack(anchor="w")
        self.above = tk.Canvas(views, width=VIEW[0], height=VIEW[1], bg="#dfe5ea", highlightthickness=1,
                               highlightbackground="#9aa7b2")
        self.above.pack()
        ttk.Label(views, text="From home plate, left to right. The dashed line is the original top. Grey parts are buildings and stay.").pack(
            anchor="w", pady=(6, 0))
        self.ahead = tk.Canvas(views, width=FRONT[0], height=FRONT[1], bg=SKY, highlightthickness=1,
                               highlightbackground="#9aa7b2")
        self.ahead.pack()
        for canvas in (self.above, self.ahead):
            canvas.bind("<Button-1>", lambda e, c=canvas: self.pick(c, e.x))
        self.ahead.bind("<B1-Motion>", self.drag)

        side = ttk.Frame(self, padding=(14, 0, 0, 0))
        side.grid(row=1, column=1, sticky="ns")
        ttk.Label(side, text="Points on the wall (use the arrow keys)").grid(row=0, column=0, columnspan=3, sticky="w")
        self.table = ttk.Treeview(side, columns=("place", "away", "top", "in"), show="headings", height=9,
                                  selectmode="browse")
        for key, title, width in (("place", "Place", 166), ("away", "From home", 98), ("top", "Height", 62),
                                  ("in", "Moved", 62)):
            self.table.heading(key, text=title)
            self.table.column(key, width=width, anchor="w" if key == "place" else "e", stretch=False)
        self.table.grid(row=1, column=0, columnspan=3, sticky="ew")
        self.table.bind("<<TreeviewSelect>>", lambda _: self.selected())
        self.top_value, self.in_value = tk.StringVar(), tk.StringVar()
        self.spins = []
        for row, (text, value, step) in enumerate((("Height of the top", self.top_value, 0.5),
                                                   ("Move toward home", self.in_value, 0.5)), 2):
            ttk.Label(side, text=text).grid(row=row, column=0, sticky="w", pady=(8, 0))
            spin = ttk.Spinbox(side, textvariable=value, from_=-20, to=40, increment=step, width=7, command=self.apply)
            spin.grid(row=row, column=1, sticky="w", pady=(8, 0))
            spin.bind("<Return>", lambda _: self.apply())
            spin.bind("<FocusOut>", lambda _: self.apply())
            self.spins.append(spin)
        self.feet = tk.StringVar()
        ttk.Label(side, textvariable=self.feet).grid(row=2, column=2, rowspan=2, sticky="w", padx=8)
        ttk.Label(side, text="Change").grid(row=4, column=0, sticky="w", pady=(8, 0))
        self.area = tk.StringVar(value="This point")
        self.area_box = ttk.Combobox(side, values=list(AREAS), textvariable=self.area, state="readonly", width=15)
        self.area_box.grid(row=4, column=1, columnspan=2, sticky="w", pady=(8, 0))
        self.limits = tk.StringVar()
        ttk.Label(side, textvariable=self.limits, wraplength=350, justify="left").grid(
            row=5, column=0, columnspan=3, sticky="w", pady=(8, 0))
        row = ttk.Frame(side)
        row.grid(row=6, column=0, columnspan=3, sticky="w", pady=(8, 0))
        self.buttons = [ttk.Button(row, text="Reset this point", command=self.reset),
                        ttk.Button(row, text="Check this wall", command=self.check)]
        for button in self.buttons:
            button.pack(side="left", padx=(0, 8))
        self.verdict = tk.StringVar()
        self.verdict_label = tk.Label(side, textvariable=self.verdict, wraplength=350, justify="left", anchor="w")
        self.verdict_label.grid(row=7, column=0, columnspan=3, sticky="w", pady=(8, 0))
        ttk.Label(side, wraplength=350, justify="left", foreground="#4b5a66", text=(
            "One unit is one metre, or 3.28 feet, because the bases are 90 feet apart. "
            "The wall runs straight from point to point.")).grid(row=8, column=0, columnspan=3, sticky="w", pady=(8, 0))
        first = next(p for p in self.parks.values() if p.editable)
        self.choose(first)

    # ---- Choosing ------------------------------------------------------------------------------------------
    def choose(self, park):
        self.park, self.checked = park, None
        self.park_name.set(next(n for n, p in self.names.items() if p is park))
        self.start_box.configure(values=[ORIGINAL, *park.examples])
        self.table.delete(*self.table.get_children())
        for p in park.points:
            self.table.insert("", "end", iid=str(p.number))
        self.begin(ORIGINAL)
        self.load_field()

    def begin(self, name):
        self.start.set(name)
        self.name = name
        self.changes = {} if name == ORIGINAL else walls.example(self.park, name)
        self.checked = None
        self.refresh()
        moved = [str(i) for i in sorted(self.changes)] or list(self.table.get_children())
        if moved:
            self.table.selection_set(moved[0])
            self.table.focus(moved[0])
            self.table.see(moved[0])
        self.selected()

    def load_field(self):
        """Show the ground of the user's own disc. Only this window reads it, and nothing is saved."""
        path, park = self.iso(), self.park
        if park.slug in self.shapes or not path or self.busy:
            return

        def read(_):
            with closing(g.load(path)) as disc:
                stock = disc(park.slot)[0]
            if sha256(stock).hexdigest() != park.sha256:
                raise ValueError("This game does not have the original %s." % park.name)
            return field_shapes(stock)

        def show(shapes):
            self.shapes[park.slug] = shapes
            self.refresh()
            self.say("%s is loaded.%s" % (park.name, " Pick a point to change it." if park.editable else ""))
            if self.park.slug not in self.shapes:
                self.load_field()
        self.job("Reading %s from your game…" % park.name, read, show)

    # ---- Changing -------------------------------------------------------------------------------------------
    def current(self):
        chosen = self.table.selection()
        return self.park.points[int(chosen[0])] if chosen else None

    def value(self, p):
        return self.changes.get(p.number, (p.top, 0.0))

    def selected(self):
        p = self.current()
        if not p:
            for text in (self.top_value, self.in_value, self.feet, self.limits):
                text.set("")
            self.refresh()
            return
        top, inward = self.value(p)
        self.top_value.set("%g" % round(top, 2))
        self.in_value.set("%g" % round(inward, 2))
        self.spins[0].configure(from_=p.low, to=p.high)
        self.spins[1].configure(from_=p.out, to=p.near)
        self.limits.set("Height: %s. %s\n%s %s" % (
            walls.spread(p.low, p.high), p.why["top"], walls.sideways(p), p.why["in"]))
        self.refresh()

    def apply(self):
        p = self.current()
        if not p or self.busy or not self.park.editable:
            return
        values = []
        for text, old in ((self.top_value, self.value(p)[0]), (self.in_value, self.value(p)[1])):
            try:
                value = float(text.get().replace(",", "."))
                values.append(value if math.isfinite(value) else old)
            except ValueError:
                values.append(old)
        new, old = tuple(values), self.value(p)
        if all(abs(a - b) < 0.004 for a, b in zip(new, old)):
            return
        self.change(p, new, old)

    def change(self, p, new, old):
        """Give one point, or a whole part of the field, the new height or distance. Points that may not move stay."""
        area = AREAS[self.area.get()]
        for q in self.park.points:
            if q is not p and not (area and area[0] <= q.angle <= area[1]):
                continue
            top, inward = self.value(q)
            if abs(new[0] - old[0]) > 0.004:
                top = new[0] if q is p else min(q.high, max(q.low, new[0]))
            if abs(new[1] - old[1]) > 0.004:
                inward = new[1] if q is p else min(q.near, max(q.out, new[1]))
            self.changes[q.number] = top, inward
        self.touched()

    def touched(self):
        self.changes = {i: v for i, v in self.changes.items() if walls.changed(self.park.points[i], *v)}
        self.checked = None
        if self.name == ORIGINAL or self.name in self.park.examples:
            self.name = "My " + self.park.name + " wall"
        self.selected()

    def reset(self):
        p = self.current()
        if p and self.changes.pop(p.number, None):
            self.touched()

    # ---- Files ----------------------------------------------------------------------------------------------
    def open(self):
        path = filedialog.askopenfilename(parent=self, filetypes=[("Wall design", "*.park-walls.json"), ("All files", "*")])
        if path:
            self.read(path)

    def read(self, path):
        try:
            with open(path, "rb") as f:
                park, name, changes = walls.parse(f.read(walls.MAX_BYTES + 1))
        except (walls.WallError, OSError) as e:
            self.say("Stopped. %s" % e)
            return
        self.choose(self.parks[park.slug])
        self.changes, self.name = changes, name
        self.start.set(name)
        self.selected()
        self.say("Opened %s." % name)

    def save(self):
        path = filedialog.asksaveasfilename(parent=self, defaultextension=".park-walls.json",
                                            initialfile=self.name + ".park-walls.json",
                                            filetypes=[("Wall design", "*.park-walls.json")])
        if path:
            self.name = Path(path).name.replace(".park-walls.json", "")[:60] or self.name
            Path(path).write_bytes(self.design())
            self.say("Saved the design. It holds only your changes and no game data.")

    def design(self):
        return walls.design(self.park, self.name, self.changes)

    # ---- Checking --------------------------------------------------------------------------------------------
    def check(self):
        found = walls.problems(self.park, self.changes)
        if found or not self.changes:
            self.refresh()
            return
        path, park, changes = self.iso(), self.park, dict(self.changes)
        if not path:
            self.say("Choose your original game first. The full check needs the real park.")
            return

        def run(_):
            with closing(g.load(path)) as disc:
                try:
                    return walls.build_files(lambda slot: disc(slot)[0], park, changes)[1]
                except walls.WallError as e:
                    return str(e)

        def show(result):
            if park is self.park and changes == self.changes:
                self.checked = result
            self.refresh()
            self.say("Check finished.")
        self.job("Checking every part of this wall…", run, show)

    # ---- Drawing -----------------------------------------------------------------------------------------------
    def refresh(self):
        if not self.park:
            return
        for p in self.park.points:
            top, inward = self.value(p)
            self.table.item(str(p.number), values=(
                p.label, "%d ft" % round(walls.feet(p.away - inward)), "%.1f" % top, "%.1f" % inward if inward else "–"))
        p = self.current()
        if p:
            top, inward = self.value(p)
            self.feet.set("%.0f ft high\n%.0f ft from home" % (walls.feet(top), walls.feet(p.away - inward)))
        found = walls.problems(self.park, self.changes) if self.changes or not self.park.editable else []
        if found:
            text, colour = "Not allowed. " + "\n".join(found[:3]), "#a52a1a"
        elif not self.changes:
            text, colour = "This is the original wall. " + self.park.why, INK
        elif isinstance(self.checked, str):
            text, colour = "Not safe. " + self.checked, "#a52a1a"
        elif self.checked:
            text, colour = "Passed all %d checks." % len(self.checked["validation"]["checks"]), "#1d6b3a"
        else:
            text, colour = "Within the limits. The full check runs before anything is built.", INK
        if self.park.notes:
            text += "\n" + " ".join(self.park.notes)
        self.verdict.set(text)
        self.verdict_label.configure(fg=colour)
        enabled = ["!disabled"] if self.park.editable and not self.busy else ["disabled"]
        for control in (*self.spins, *self.buttons, self.save_button):
            control.state(enabled)
        if p:       # a height or place that can never change is greyed out, and the reason stands below
            for spin, fixed in zip(self.spins, (p.high - p.low < 0.01, p.near == p.out)):
                if fixed:
                    spin.state(["disabled"])
        self.draw_above()
        self.draw_ahead()

    def spot(self, x, z):
        scale = min(VIEW[0] / 150, VIEW[1] / 112)
        return VIEW[0] / 2 + x * scale, VIEW[1] - 10 - z * scale

    def draw_above(self):
        c, park = self.above, self.park
        c.delete("all")
        for colour, corners in self.shapes.get(park.slug, ()):
            c.create_polygon([n for v in corners for n in self.spot(*v)], fill=colour, outline="")
        for units in (60, 80, 100):
            ring = [n for a in range(-50, 51, 5) for n in self.spot(units * math.sin(math.radians(a)),
                                                                   units * math.cos(math.radians(a)))]
            c.create_line(ring, fill="#7d8a95", dash=(2, 4))
            c.create_text(*self.spot(0, units - 2.5), text="%d ft" % round(walls.feet(units)), fill=INK, font=("Helvetica", 9))
        if not park.line:
            c.create_text(VIEW[0] / 2, 30, text="This park has no wall map.", fill=INK)
            return
        c.create_line([n for r in walls.Shape(park, {}).corners() for n in self.spot(r[0], r[1])], fill=STOCK, width=3, dash=(5, 4))
        rows = walls.Shape(park, self.changes).corners()
        for a, b in zip(rows, rows[1:]):
            still = a[3] in park.fixed or not park.points
            c.create_line(*self.spot(a[0], a[1]), *self.spot(b[0], b[1]), fill=STOCK if still else NEW, width=3)
        for p in park.points:
            x, z, _ = p.moved(0, self.value(p)[1])
            self.dot(c, *self.spot(x, z), p)

    def dot(self, canvas, x, y, p):
        picked = p is self.current()
        r = 7 if picked else 4
        canvas.create_oval(x - r, y - r, x + r, y + r, fill=PICKED if picked else "white", outline=INK, width=1)
        if picked:
            canvas.create_text(x, y - 14, text=p.label, fill=INK, font=("Helvetica", 10, "bold"))

    def height_scale(self):
        tallest = max([p.high for p in self.park.points] + [top for ends in self.park.tops for top in ends] + [8]) + 2
        return (FRONT[1] - 26) / tallest

    def side(self, angle):
        return FRONT[0] / 2 + angle * (FRONT[0] - 50) / 112

    def draw_ahead(self):
        c, park = self.ahead, self.park
        c.delete("all")
        if not park.line:
            return
        scale, floor = self.height_scale(), FRONT[1] - 16
        for units in range(0, 60, 4):
            y = floor - units * scale
            if y > 4:
                c.create_line(30, y, FRONT[0], y, fill="#cdd6de")
                c.create_text(4, y, text="%d" % units, anchor="w", fill=INK, font=("Helvetica", 9))

        def row(shape, run=None):
            return [(self.side(math.degrees(math.atan2(r[0], r[1]))), floor - r[2] * scale) for r in shape.corners()
                    if run is None or r[3] == run]
        shape, old = walls.Shape(park, self.changes), row(walls.Shape(park, {}))
        for run in range(len(park.tops)):       # buildings and other parts that stay are grey
            part, still = row(shape, run), run in park.fixed or not park.points
            c.create_polygon([n for v in [(part[0][0], floor), *part, (part[-1][0], floor)] for n in v],
                             fill="#b9c2ca" if still else "#d98a80", outline=STOCK if still else NEW)
        c.create_line([n for v in old for n in v], fill=INK, dash=(5, 4), width=2)
        for a, text in ((-45, "left pole"), (45, "right pole")):
            c.create_line(self.side(a), 0, self.side(a), floor, fill="#c9a500", width=2)
            c.create_text(self.side(a) + (4 if a > 0 else -4), 10, text=text, anchor="w" if a > 0 else "e", fill=INK, font=("Helvetica", 9))
        for p in park.points:
            top, inward = self.value(p)
            x, z, _ = p.moved(0, inward)
            self.dot(c, self.side(math.degrees(math.atan2(x, z))), floor - top * scale, p)

    def pick(self, canvas, x):
        if not self.park.points or self.busy:
            return
        canvas.focus_set()
        spot = (lambda p: self.spot(*p.moved(0, self.value(p)[1])[:2])[0]) if canvas is self.above else (
            lambda p: self.side(p.angle))
        near = min(self.park.points, key=lambda p: abs(spot(p) - x))
        self.table.selection_set(str(near.number))
        self.table.focus(str(near.number))
        self.table.see(str(near.number))

    def drag(self, event):
        p = self.current()
        if not p or self.busy or not self.park.editable:
            return
        top = round((FRONT[1] - 16 - event.y) / self.height_scale() * 2) / 2
        old = self.value(p)
        self.change(p, (min(p.high, max(p.low, top)), old[1]), old)

    def lock(self, busy):
        """Called by the window while slow work runs."""
        self.busy = busy
        for box in (self.park_box, self.start_box, self.area_box):
            box.configure(state="disabled" if busy else "readonly")
        self.open_button.state(["disabled" if busy else "!disabled"])
        self.table.configure(selectmode="none" if busy else "browse")
        self.refresh()
