"""Cross-check the editor and geometry writer at every legal center and bend step."""
import json
from pathlib import Path
import subprocess
import unittest

import release
from release import g


class Preview(unittest.TestCase):
    def test_shared_corners(self):
        script = """
import {wallPoints,checkRules} from "./ui/layout.mjs";
for (const left of [40,75]) for (const right of [40,65]) {
  for (let center=0;center<=40;center++) for (let bend=0;bend<=40;bend++) {
    const wall={left,center,right,bend};
    let points=null;
    try { checkRules("mario-stadium",{wall,hazards:"stock"});points=wallPoints(wall); }
    catch (e) {if (!e.message.includes("right-center")) throw e;}
    console.log(JSON.stringify([wall,points]));
  }
}
"""
        output = subprocess.check_output(["node", "--input-type=module", "-e", script],
                                         cwd=Path(__file__).resolve().parents[1], text=True)
        self.assertEqual(len(output.splitlines()), 4 * 41 * 41)
        for line in output.splitlines():
            wall, points = json.loads(line)
            try:
                shape = g.Shape(release.wall_keys(wall))
            except g.Unsupported:
                self.assertIsNone(points, wall)
                continue
            self.assertIsNotNone(points, wall)
            self.assertEqual(len(points), 11)
            for point in points:
                i, t = point["run"], point["t"]
                (x, z), (end_x, end_z) = g.CORNERS[i:i+2]
                rise, dx, dz = shape.at(i, t)
                self.assertAlmostEqual(point["height"], g.TOP + rise, msg=wall)
                self.assertAlmostEqual(point["x"], x + (end_x-x)*t + dx, msg=wall)
                self.assertAlmostEqual(point["z"], z + (end_z-z)*t + dz, msg=wall)


if __name__ == "__main__":
    unittest.main()
