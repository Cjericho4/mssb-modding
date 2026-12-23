#!/usr/bin/env python3
"""Write hazards.inc: what the code changes in game.rel when an extra page loads a park. Run by build.sh.

Page 2: no hazards. The patch sites are from "Hazardless Stadiums" by LittleCoaks, PeacockSlayer and DannyBoy
(github.com/ProjectRio/gecko): the park loaders are told they are in a minigame, which has no hazards.
Page 3: more of each park's own hazards, using the empty spots in the game's placement lists.
game.rel is loaded fresh for every match, so nothing has to be put back."""
import struct

DATA = 0x807B1600                      # game.rel .data
PLANTS, THWOMPS, FIRES, TORNADOES, CANNONS, BARRELS = (DATA + x for x in (0x18ED0, 0x17514, 0x175FC, 0x18364, 0x1B884, 0x1B8FC))
MARIO, BOWSER, WARIO, YOSHI, PEACH, DK = range(6)
NOP, R0_0, R0_7, R3_0 = 0x60000000, 0x38000000, 0x38000007, 0x38600000
f = lambda *v: struct.pack(">%df" % len(v), *v)


def run(base, size, first, rows, end):
    """Rows for a placement list from entry `first`, then the end mark."""
    return base + size * first, b"".join(rows) + end


plants = [f(x, 0, z, 0) + bytes([0, 1, group, 0]) + f(0, 360) for x, z, group in ((0, 66, 7), (0, 84, 8), (-50, 60, 9), (50, 60, 9))]
thwomps = [f(x, -18, z, turn) + bytes([2, 1, group, 2]) for x, z, turn, group in
           ((-57, 57.5, 300, 3), (-23.5, 88.4, 340, 3), (57, 57.5, 60, 4), (23.5, 88.4, 20, 4))]
fires = [f(x, 5.5, z, 0) + bytes([3, 1, group, 3]) + struct.pack(">2h", base, spread) for x, z, group, base, spread in
         ((-48, 25, 1, 340, 40), (-43, 56, 1, 225, 90), (45, 23, 3, 200, 40), (43, 56, 3, 225, 90))]
tornadoes = [f(x, 7, z) + bytes([3, 1, 2, 0]) + f(turn, 1, 1, 1, -60, 45, 60, 10, 4) for x, z, turn in ((0, 62, 0), (46, 60, 30), (-46, 60, 330))]
guns = [(0, 100, 0), (-17, 98.6, 20), (17, 98.6, -20)]
CHANGES = {
    (2, WARIO): [(0x8070FC30, NOP), (0x8071339C, R0_0), (TORNADOES, f(100)), (TORNADOES + 0x34, f(100))],
    (2, BOWSER): [(0x807056C8, R3_0), (0x80706D00, R0_0)],
    (2, YOSHI): [(0x80724428, R0_7)],
    (2, PEACH): [(0x80739A28, R0_7)],
    (2, DK): [(0x80736D08, R0_7), (0x807343A4, NOP), (0x807343B0, NOP)],
    (3, YOSHI): [run(PLANTS, 28, 6, plants, f(0, 0, 0, 0) + bytes([2, 0, 255, 0]))],
    (3, BOWSER): [run(THWOMPS, 20, 6, thwomps, f(0, 0, 0, 0) + bytes([7, 0, 255, 7])),
                  run(FIRES, 24, 6, fires, f(0, 0, 0, 0) + bytes([7, 0, 255, 7]))],
    (3, WARIO): [run(TORNADOES, 52, 2, tornadoes, f(0, 0, 0) + bytes([13, 0, 0, 0]))],
    (3, DK): [run(CANNONS, 20, 2, [f(x, 4, z, turn) + bytes([1, 1, 1, 0]) for x, z, turn in guns], f(0, 0, 0, 0) + bytes([6, 0, 255, 0])),
              run(BARRELS, 20, 2, [f(x, 10, z, turn) + bytes([0, 1, 1, 0]) for x, z, turn in guns], f(0, 0, 0, 0) + bytes([6, 0, 255, 0]))],
}

if __name__ == "__main__":
    print("# page << 8 | park + 1, address, word count, words. Made by hazards.py")
    for (page, park), changes in CHANGES.items():
        for address, value in changes:
            b = struct.pack(">I", value) if isinstance(value, int) else value
            words = struct.unpack(">%dI" % (len(b) // 4), b)
            print("\t.long " + ", ".join("0x%08X" % w for w in (page << 8 | park + 1, address, len(words)) + words))
    print("\t.long 0")
