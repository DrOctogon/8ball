//! Metrics of the bundled TrueType font, read from the few tables the PDF writer needs. The file is
//! fixed and shipped with the crate, so a malformed table is a build defect (tests read it).

/// Liberation Sans Regular 2.1.5 (SIL Open Font License, `fonts/LiberationSans-LICENSE.txt`).
pub(crate) const LIBERATION_SANS: &[u8] = include_bytes!("../fonts/LiberationSans-Regular.ttf");

fn u16_at(d: &[u8], at: usize) -> u16 {
    u16::from_be_bytes([d[at], d[at + 1]])
}

fn i16_at(d: &[u8], at: usize) -> i16 {
    i16::from_be_bytes([d[at], d[at + 1]])
}

fn u32_at(d: &[u8], at: usize) -> usize {
    u32::from_be_bytes([d[at], d[at + 1], d[at + 2], d[at + 3]]) as usize
}

pub(crate) struct Font {
    /// The Windows Unicode BMP (3, 1) `cmap` subtable, format 4.
    cmap: &'static [u8],
    hmtx: &'static [u8],
    h_metrics: u16,
    pub(crate) units_per_em: u16,
    /// xMin, yMin, xMax, yMax.
    pub(crate) bbox: [i16; 4],
    pub(crate) ascender: i16,
    pub(crate) descender: i16,
    pub(crate) cap_height: i16,
}

impl Font {
    pub(crate) fn liberation_sans() -> Font {
        let data = LIBERATION_SANS;
        let tables = usize::from(u16_at(data, 4));
        let table = |tag: &[u8; 4]| {
            let r = (0..tables)
                .map(|i| 12 + 16 * i)
                .find(|&r| &data[r..r + 4] == tag)
                .expect("font table present");
            let at = u32_at(data, r + 8);
            &data[at..at + u32_at(data, r + 12)]
        };
        let (head, hhea, os2, cmap) = (
            table(b"head"),
            table(b"hhea"),
            table(b"OS/2"),
            table(b"cmap"),
        );
        let subtable = (0..usize::from(u16_at(cmap, 2)))
            .map(|i| 4 + 8 * i)
            .find(|&r| u16_at(cmap, r) == 3 && u16_at(cmap, r + 2) == 1)
            .map(|r| &cmap[u32_at(cmap, r + 4)..])
            .expect("a Windows Unicode BMP cmap");
        assert_eq!(u16_at(subtable, 0), 4, "cmap format 4");
        let ascender = i16_at(hhea, 4);
        Font {
            cmap: subtable,
            hmtx: table(b"hmtx"),
            h_metrics: u16_at(hhea, 34),
            units_per_em: u16_at(head, 18),
            bbox: [36, 38, 40, 42].map(|at| i16_at(head, at)),
            ascender,
            descender: i16_at(hhea, 6),
            cap_height: if u16_at(os2, 0) >= 2 {
                i16_at(os2, 88)
            } else {
                ascender
            },
        }
    }

    /// Glyph of a character (`None`: not in the font).
    pub(crate) fn glyph(&self, c: char) -> Option<u16> {
        let c = u16::try_from(u32::from(c)).ok()?;
        let t = self.cmap;
        let seg2 = usize::from(u16_at(t, 6));
        let (ends, starts) = (14, 16 + seg2);
        let (deltas, ranges) = (starts + seg2, starts + 2 * seg2);
        let i = (0..seg2).step_by(2).find(|&i| c <= u16_at(t, ends + i))?;
        let start = u16_at(t, starts + i);
        if c < start {
            return None;
        }
        let delta = u16_at(t, deltas + i);
        let offset = usize::from(u16_at(t, ranges + i));
        let g = if offset == 0 {
            c.wrapping_add(delta)
        } else {
            match u16_at(t, ranges + i + offset + 2 * usize::from(c - start)) {
                0 => 0,
                g => g.wrapping_add(delta),
            }
        };
        (g != 0).then_some(g)
    }

    /// Horizontal advance of a glyph, in font units.
    pub(crate) fn advance(&self, g: u16) -> u16 {
        u16_at(self.hmtx, 4 * usize::from(g.min(self.h_metrics - 1)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_liberation_sans_metrics() {
        let f = Font::liberation_sans();
        assert_eq!(f.units_per_em, 2048);
        // Arial-compatible advances: space 569, A 1366, 0 1139 units.
        let adv = |c| f.advance(f.glyph(c).unwrap());
        assert_eq!((adv(' '), adv('A'), adv('0')), (569, 1366, 1139));
        for c in ['−', '∞', '≈', '—', '·', '€', 'é'] {
            assert!(f.glyph(c).is_some(), "{c}");
        }
        assert_eq!(f.glyph('\u{e000}'), None);
        assert!(f.ascender > 0 && f.descender < 0 && f.cap_height > 0);
    }
}
