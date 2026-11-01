"""frames: every frame of a capture window is byte-identical to the golden's frame with the
same window index (PNG bytes; same encoder, so same pixels <=> same bytes)."""
import hashlib


def frame_hashes(run, capture):
    folder = run["dir"] / "frames" / capture
    return [hashlib.sha256((folder / n).read_bytes()).hexdigest()
            for n in run["session"]["capture_frames"].get(capture, [])]


def check(spec, run, golden, ctx):
    from . import verdict
    cid = spec["capture"]
    name = "frames.%s" % cid
    cap = run["session"]["captures"].get(cid)
    if cap is None:
        return [verdict(name, False, "MISSING_CAPTURE", "capture %s never started" % cid)]
    if cap["end_frame"] - cap["first_frame"] != cap["frames"]:
        return [verdict(name, False, "HARNESS_ERROR", "%d frames dumped over %d retraces" % (
            cap["end_frame"] - cap["first_frame"], cap["frames"]))]
    if golden is None:
        return [verdict(name, True, skip=True, detail="no golden")]
    a, b = frame_hashes(run, cid), frame_hashes(golden, cid)
    bad = [k for k in range(max(len(a), len(b))) if k >= len(a) or k >= len(b) or a[k] != b[k]]
    cls = "NONDETERMINISTIC" if ctx["mode"] == "determinism" else "FRAME_MISMATCH"
    limit = ctx["thresholds"]["frames"]["max_differing_frames"]
    return [verdict(name, len(bad) <= limit, cls,
                    "%d of %d frames differ%s" % (len(bad), len(a), (" (first: window frame %d)" %
                                                                    bad[0]) if bad else ""),
                    bad[0] if bad else None, ["frames/%s/%04d.png" % (cid, bad[0])] if bad else [],
                    metrics={"differing_frames": len(bad), "frames": len(a)})]
