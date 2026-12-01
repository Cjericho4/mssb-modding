//! Retail fn_8004B7F4 selects a wrist glove in the field and gates two other attachment
//! bones with the batter's hand animation keys. A runner has neither. The body skeleton
//! keeps playing when an attachment is hidden.
use super::*;
use std::collections::BTreeSet;

#[derive(Clone, Copy, Eq, PartialEq, Ord, PartialOrd)]
pub(super) struct Piece {
    pub(super) bone: u16,
    slot: usize,
    pub(super) shape: usize,
}

impl From<&Attachment> for Piece {
    fn from(hand: &Attachment) -> Self {
        Self {
            bone: hand.bone_id,
            slot: hand.slot,
            shape: hand.shape,
        }
    }
}

type Frame = [Option<Piece>; 2];

pub(super) fn uses_special_hands(dol: &Dol, character: usize) -> Result<bool> {
    Ok(matches!(
        crate::goomba::hand_model(dol, character)?,
        40 | 41
    ))
}

struct KeyTrack {
    duration: usize,
    keys: Vec<u32>,
}

impl KeyTrack {
    fn read(item: &[u8], category: usize, index: usize) -> Result<Self> {
        let mut track = Self {
            duration: 0,
            keys: vec![],
        };
        if let Some(offset) = hand_track(item, category, index)? {
            let r = Reader(item);
            track.duration = r.u16(offset)? as usize;
            for i in 0..usize::from(r.u16(offset + 2)?) {
                track.keys.push(r.u32(offset + 4 + i * 4)?);
            }
        }
        Ok(track)
    }

    // fn_80024DB0 loops the item track at its own duration. fn_80024D2C reads the
    // last key at or before the current frame. The default track has no visibility flag.
    fn key_at(&self, frame: usize) -> u32 {
        let time = frame.checked_rem(self.duration).unwrap_or(0);
        self.keys
            .iter()
            .rev()
            .copied()
            .find(|word| ((word >> 16) & 0xfff) as usize <= time)
            .unwrap_or(0)
    }
}

fn frame(category: usize, slots: [usize; 2], throwing_hand: usize, keys: [u32; 2]) -> Frame {
    std::array::from_fn(|side| {
        let bone = match category {
            // The normal-match actor at slot 9 has the batting flag. Running (category 1)
            // uses slots 10..12, where the flag is clear. Extras clear all four items.
            0 if keys[side] & 0x2000_0000 != 0 => [60, 61][side],
            2..=4 if throwing_hand == side => SUBITEM_BONES[side],
            _ => return None,
        };
        Some(Piece {
            bone,
            slot: slots[side],
            shape: (keys[side] & 0xff) as usize,
        })
    })
}

#[derive(Default)]
pub(super) struct Hands {
    pub(super) pieces: Vec<Attachment>,
    pub(super) clips: Vec<Vec<Frame>>,
    pub(super) nodes: Vec<(Piece, usize)>,
}

impl Hands {
    pub(super) fn attachments(
        &mut self,
        disc: &Disc,
        dol: &Dol,
        c: usize,
        sequences: &[(usize, usize, &[Track])],
    ) -> Result<Vec<Attachment>> {
        let stats = disc.read("ZZZZ.dat", STATS_OFFSET + c as u64 * 0xA0, 0xA0)?;
        let items: Vec<_> = (0..6)
            .map(|s| disc.load("ZZZZ.dat", dol.desc(ADDR_SUBITEM_FILES, c * 6 + s)?, 0))
            .collect::<Result<_>>()?;
        let mut pieces = BTreeSet::new();
        for &(track, sequence, tracks) in sequences {
            let (category, index) = clip_action(track, sequence);
            let slots = attachment_slots(&stats, category);
            let left = KeyTrack::read(&items[slots[0]], category, index)?;
            let right = KeyTrack::read(&items[slots[1]], category, index)?;
            let duration = tracks.iter().map(|t| t.duration).fold(0.0, f64::max);
            let mut frames = Vec::new();
            for t in 0..=duration.floor() as usize {
                let hands = frame(
                    category,
                    slots,
                    usize::from(stats[0x26] != 0),
                    [left.key_at(t), right.key_at(t)],
                );
                pieces.extend(hands.iter().flatten().copied());
                frames.push(hands);
            }
            self.clips.push(frames);
        }
        pieces
            .into_iter()
            .map(|p| {
                Ok(Attachment {
                    bone_id: p.bone,
                    slot: p.slot,
                    shape: p.shape,
                    data: apply_morph(&items[p.slot], p.shape)?,
                })
            })
            .collect()
    }

    pub(super) fn animation(&self, index: usize) -> Animation<'_> {
        Animation {
            nodes: &self.nodes,
            frames: self.clips.get(index).map(Vec::as_slice).unwrap_or(&[]),
        }
    }
}

pub(super) struct Animation<'a> {
    nodes: &'a [(Piece, usize)],
    frames: &'a [Frame],
}

impl Animation<'_> {
    pub(super) fn write(
        &self,
        buffer: &mut Buffer,
        samplers: &mut Vec<Value>,
        channels: &mut Vec<Value>,
    ) -> Result<()> {
        for &(piece, node) in self.nodes {
            let mut previous = None;
            let mut times = Vec::new();
            let mut scales = Vec::new();
            for (i, frame) in self.frames.iter().enumerate() {
                let visible = frame.contains(&Some(piece));
                if previous == Some(visible) {
                    continue;
                }
                previous = Some(visible);
                times.push(i as f64 / FPS);
                scales.extend([if visible { 1.0 } else { 0.0 }; 3]);
            }
            let input = buffer.floats(&times, "SCALAR", None)?;
            let output = buffer.floats(&scales, "VEC3", None)?;
            channels.push(json!({"sampler":samplers.len(),"target":{"node":node,"path":"scale"}}));
            samplers.push(json!({"input":input,"output":output,"interpolation":"STEP"}));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn goomba_hands_follow_the_last_key_and_loop_independently_of_the_body() {
        let track = KeyTrack {
            duration: 12,
            keys: vec![0x1001_6402, 0x2003_6401, 0x2008_6401, 0x0008_6400],
        };
        assert_eq!(track.key_at(0), 0);
        assert_eq!(track.key_at(2), 0x1001_6402);
        assert_eq!(track.key_at(3), 0x2003_6401);
        assert_eq!(track.key_at(8), 0x0008_6400);
        assert_eq!(track.key_at(15), 0x2003_6401);
    }

    #[test]
    fn goombas_use_one_glove_and_only_flagged_batting_hands() {
        let both = [0x2000_6401, 0x2000_6402];
        for arm in 0..2 {
            let slots = if arm == 0 { [2, 1] } else { [4, 3] };
            for category in 2..=4 {
                let hands = frame(category, slots, arm, both);
                assert_eq!(hands[arm].unwrap().bone, SUBITEM_BONES[arm]);
                assert!(hands[1 - arm].is_none());
            }
            for slots in [[4, 5], [0, 1]] {
                let hands = frame(0, slots, arm, [both[0], 0]);
                assert_eq!(
                    hands[0].map(|p| (p.bone, p.slot, p.shape)),
                    Some((60, slots[0], 1))
                );
                assert!(hands[1].is_none());
                assert_eq!(frame(0, slots, arm, both)[1].unwrap().bone, 61);
                for hidden in [1, 5] {
                    assert!(frame(hidden, slots, arm, both).iter().all(Option::is_none));
                }
            }
        }
    }
}
