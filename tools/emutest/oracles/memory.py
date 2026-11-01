"""memory: values captured at a breakpoint (registers, reads), at a capture anchor or in an end
snapshot equal what the scenario expects, e.g. the preview loader's charID argument."""


def lookup(record, path):
    for part in path.split("."):
        if not isinstance(record, dict) or part not in record:
            return None
        record = record[part]
    return record


def check(spec, run, golden, ctx):
    from . import verdict
    name = "memory.%s" % spec["id"]
    s = run["session"]
    at = spec["at"]
    record = next((e for e in s["events"] if e["kind"] == "break" and e["name"] == at), None)
    if record is None and at in s["captures"]:
        record = s["captures"][at]["reads"]
    if record is None:
        return [verdict(name, False, spec.get("class", "MEMORY_MISMATCH"), "%s never seen" % at)]
    bad = ["%s = %s, want %s" % (k, lookup(record, k), v) for k, v in spec["expect"].items()
           if lookup(record, k) != v]
    return [verdict(name, not bad, spec.get("class", "MEMORY_MISMATCH"), "; ".join(bad) or
                    ", ".join("%s = %s" % kv for kv in spec["expect"].items()),
                    record.get("retrace"))]
