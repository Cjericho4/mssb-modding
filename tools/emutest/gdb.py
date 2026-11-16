"""Minimal GDB remote-protocol client for Dolphin's stub ([General] GDBPort).

Only what the harness uses: m (chunked), M, p, Z0/z0, c, Ctrl-C. Dolphin sometimes sends a stop
reply twice (after an interrupt); stale stop replies are skipped wherever a command reply is
expected, and `settle()` makes sure the CPU really is stopped before structured reads.
"""
import socket
import struct
import time

CHUNK = 0x1380  # bytes per m packet (Dolphin 2503 answers 4992, refuses 8192)
# Each request costs one turn of the stub's ~40 ms loop, but the stub answers every request
# already queued in that turn, so reads are pipelined: send them all, then collect the replies.


def checksum(text):
    return sum(text.encode()) & 0xFF


class GdbError(Exception):
    pass


class Gdb:
    def __init__(self, port, host="127.0.0.1", connect_timeout=60):
        deadline = time.time() + connect_timeout
        while True:
            try:
                self.sock = socket.create_connection((host, port), timeout=5)
                break
            except OSError:
                if time.time() > deadline:
                    raise GdbError("no GDB stub on port %d" % port)
                time.sleep(0.2)
        self.sock.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
        self.buf = b""
        self.running = False

    def close(self):
        try:
            self.sock.close()
        except OSError:
            pass

    def send(self, packet):
        self.sock.sendall(("$%s#%02x" % (packet, checksum(packet))).encode())

    def recv(self, timeout=30):
        """Next packet body; None on timeout."""
        self.sock.settimeout(timeout)
        deadline = time.time() + timeout
        while True:
            start = self.buf.find(b"$")
            end = self.buf.find(b"#", start) if start >= 0 else -1
            if start >= 0 and end >= 0 and len(self.buf) >= end + 3:
                packet = self.buf[start + 1:end].decode("latin-1")
                self.buf = self.buf[end + 3:]
                self.sock.sendall(b"+")
                return packet
            left = deadline - time.time()
            if left <= 0:
                return None
            self.sock.settimeout(left)
            try:
                data = self.sock.recv(65536)
            except socket.timeout:
                return None
            if not data:
                raise GdbError("stub closed the connection (Dolphin exited?)")
            self.buf += data

    def command(self, packet, timeout=30):
        """Send a command and return its reply, skipping stale stop replies."""
        self.send(packet)
        while True:
            reply = self.recv(timeout)
            if reply is None:
                raise GdbError("no reply to %s" % packet[:20])
            if reply[:1] in ("T", "S") and not packet.startswith("?"):
                continue
            if reply == "" and packet[0] in "mp":
                continue  # stray empty packet from an interrupt
            return reply

    # --- execution ----------------------------------------------------------------------
    def cont(self):
        self.send("c")
        self.running = True

    def wait_stop(self, timeout):
        """Wait for a stop reply after cont(); returns it, or None on timeout (still running)."""
        while True:
            reply = self.recv(timeout)
            if reply is None:
                return None
            if reply[:1] in ("T", "S"):
                self.running = False
                return reply

    def interrupt(self):
        """Ctrl-C. Dolphin 2503 answers with a stop reply, an empty packet and the stop reply
        again; all three are consumed so later command replies stay in step."""
        self.sock.sendall(b"\x03")
        reply = self.wait_stop(30)
        if reply is None:
            raise GdbError("interrupt not answered")
        for _ in range(2):
            extra = self.recv(0.5)
            if extra is None or extra[:1] in ("T", "S"):
                break
        return reply

    def settle(self):
        """Read PC until two reads agree (the CPU can still be finishing a block after ^C)."""
        last = None
        for _ in range(20):
            pc = self.reg(64)
            if pc == last:
                return pc
            last = pc
        raise GdbError("CPU did not settle")

    # --- state ----------------------------------------------------------------------------
    def reg(self, number):
        for _ in range(50):  # an empty reply: the stub has not finished stopping yet
            reply = self.command("p%x" % number)
            if reply:
                break
            time.sleep(0.02)
        if reply.startswith("E") or not reply:
            raise GdbError("p%x -> %s" % (number, reply))
        return int(reply[:8], 16)

    def read_batch(self, ranges):
        """Read several (addr, size) ranges in one pipelined round trip; returns bytes each."""
        packets = []
        for addr, size in ranges:
            for off in range(0, size, CHUNK):
                packets.append((addr + off, min(CHUNK, size - off)))
        for addr, n in packets:
            self.send("m%x,%x" % (addr, n))
        data = []
        for addr, n in packets:
            while True:
                reply = self.recv(30)
                if reply is None:
                    raise GdbError("no reply to m%x" % addr)
                if reply[:1] not in ("T", "S") and reply != "":
                    break
            if reply.startswith("E") or len(reply) != 2 * n:
                raise GdbError("m%x,%x -> %s" % (addr, n, reply[:20]))
            data.append(bytes.fromhex(reply))
        out, k = [], 0
        for addr, size in ranges:
            count = (size + CHUNK - 1) // CHUNK
            out.append(b"".join(data[k:k + count]))
            k += count
        return out

    def regs_and_reads(self, regs, ranges):
        """Registers (p) and memory ranges (m, each <= CHUNK) in one pipelined round trip, for a
        CPU already stopped and settled; returns ([int per reg], [bytes per range])."""
        for n in regs:
            self.send("p%x" % n)
        for addr, size in ranges:
            self.send("m%x,%x" % (addr, size))
        out = []
        for k in range(len(regs) + len(ranges)):
            while True:
                reply = self.recv(30)
                if reply is None:
                    raise GdbError("no reply in a register/memory batch")
                if reply[:1] not in ("T", "S") and reply != "":
                    break
            if reply.startswith("E"):
                raise GdbError("batch item %d -> %s" % (k, reply[:20]))
            out.append(reply)
        values = [int(r[:8], 16) for r in out[:len(regs)]]
        data = [bytes.fromhex(r) for r in out[len(regs):]]
        for (addr, size), d in zip(ranges, data):
            if len(d) != size:
                raise GdbError("m%x,%x -> %d bytes" % (addr, size, len(d)))
        return values, data

    def read(self, addr, size):
        return self.read_batch([(addr, size)])[0]

    def write(self, addr, data):
        reply = self.command("M%x,%x:%s" % (addr, len(data), data.hex()))
        if reply != "OK":
            raise GdbError("M%x -> %s" % (addr, reply))

    def u8(self, addr):
        return self.read(addr, 1)[0]

    def s8(self, addr):
        return struct.unpack(">b", self.read(addr, 1))[0]

    def u16(self, addr):
        return struct.unpack(">H", self.read(addr, 2))[0]

    def s16(self, addr):
        return struct.unpack(">h", self.read(addr, 2))[0]

    def u32(self, addr):
        return struct.unpack(">I", self.read(addr, 4))[0]

    def f32(self, addr):
        return struct.unpack(">f", self.read(addr, 4))[0]

    def set_break(self, addr):
        reply = self.command("Z0,%x,4" % addr)
        if reply != "OK":
            raise GdbError("Z0 %x -> %s" % (addr, reply))

    def clear_break(self, addr):
        self.command("z0,%x,4" % addr)
