//! The game's own compression. `pack` finds the shortest stream.
pub fn unpack(b: &[u8], size: usize, flags: u32) -> Option<Vec<u8>> {
    let (lb, rp) = (flags & 0xFF, flags >> 8 & 0xFF);
    let mut words = b.as_chunks::<4>().0.iter().map(|c| u32::from_be_bytes([c[0], c[1], c[2], c[3]]));
    let (mut buf, mut left) = (words.next()?, 32u32);
    let mut bits = |c: u32| -> Option<u32> {
        if left >= c {
            let v = buf & ((1 << c) - 1);
            buf = if c == 32 { 0 } else { buf >> c };
            left -= c;
            return Some(v);
        }
        let need = c - left;
        let w = words.next()?;
        let v = (if left == 0 { 0 } else { buf << need }) | (w & ((1 << need) - 1));
        buf = w >> need;
        left = 32 - need;
        Some(v)
    };
    let mut out = Vec::with_capacity(size);
    while out.len() < size {
        if bits(1)? == 1 {
            out.push(bits(8)? as u8);
        } else {
            let (back, n) = (bits(lb)? as usize + 1, bits(rp)? as usize + 2);
            for _ in 0..n {
                out.push(*out.get(out.len().checked_sub(back)?)?);
            }
        }
    }
    out.truncate(size);
    Some(out)
}

pub fn pack(d: &[u8]) -> Vec<u8> {
    const LB: u32 = 11;
    const RP: u32 = 4;
    const CHAIN: usize = 256;
    let n = d.len();
    let (max_back, max_len) = (1usize << LB, (1usize << RP) + 1);
    let (mut len, mut from) = (vec![0u16; n + 1], vec![0u16; n + 1]);
    let (mut head, mut prev) = (vec![usize::MAX; 65536], vec![usize::MAX; n + 1]);
    for p in 0..n.saturating_sub(1) {
        let key = (d[p] as usize) << 8 | d[p + 1] as usize;
        let limit = max_len.min(n - p);
        let (mut q, mut tries, mut bl, mut bb) = (head[key], 0, 0, 0);
        while q != usize::MAX && p - q <= max_back && tries < CHAIN {
            tries += 1;
            let mut l = 2;
            while l < limit && d[q + l] == d[p + l] {
                l += 1;
            }
            if l > bl {
                (bl, bb) = (l, p - q);
                if l == limit {
                    break;
                }
            }
            q = prev[q];
        }
        (len[p], from[p]) = (bl as u16, bb as u16);
        prev[p] = head[key];
        head[key] = p;
    }
    let (mut cost, mut step) = (vec![0u32; n + 1], vec![1usize; n]);
    for p in (0..n).rev() {
        let mut best = 9 + cost[p + 1];
        for l in 2..=len[p] as usize {
            let v = 1 + LB + RP + cost[p + l];
            if v < best {
                best = v;
                step[p] = l;
            }
        }
        cost[p] = best;
    }
    let (mut out, mut cur, mut fill) = (Vec::new(), 0u32, 0u32);
    let mut put = |v: u32, c: u32| {
        let room = 32 - fill;
        if c <= room {
            cur |= v << fill;
            fill += c;
            if fill == 32 {
                out.extend(cur.to_be_bytes());
                (cur, fill) = (0, 0);
            }
        } else {
            let low = c - room;
            cur |= (v >> low) << fill;
            out.extend(cur.to_be_bytes());
            cur = v & ((1 << low) - 1);
            fill = low;
        }
    };
    let mut p = 0;
    while p < n {
        let l = step[p];
        if l == 1 {
            put(1, 1);
            put(d[p] as u32, 8);
        } else {
            put(0, 1);
            put(from[p] as u32 - 1, LB);
            put(l as u32 - 2, RP);
        }
        p += l;
    }
    if fill > 0 {
        out.extend(cur.to_be_bytes());
    }
    out.resize(out.len().div_ceil(32) * 32, 0);
    out
}
