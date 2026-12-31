//! State shared by the browser and native tests.
#[cfg(target_arch = "wasm32")]
mod web;

pub const SIDE: usize = 8;
pub const COLORS: [&str; 6] = [
    "#e94560", "#533483", "#0f3460", "#00b4d8", "#f4a261", "#2a9d8f",
];
/// Rows, left to right, in the same order as the original page.
pub const SHAPES: [&[&str]; 14] = [
    &["1"],
    &["11"],
    &["1", "1"],
    &["111"],
    &["1", "1", "1"],
    &["1111"],
    &["1", "1", "1", "1"],
    &["11", "11"],
    &["111", "111", "111"],
    &["10", "10", "11"],
    &["01", "01", "11"],
    &["110", "011"],
    &["011", "110"],
    &["111", "010"],
];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Piece {
    pub shape: usize,
    pub color: usize,
}
impl Piece {
    pub fn cells(self, row: usize, col: usize) -> impl Iterator<Item = (usize, usize)> {
        SHAPES[self.shape]
            .iter()
            .enumerate()
            .flat_map(move |(r, line)| {
                line.bytes()
                    .enumerate()
                    .filter_map(move |(c, ch)| (ch == b'1').then_some((row + r, col + c)))
            })
    }
}
#[derive(Default, Debug)]
pub struct Board {
    pub cells: [[Option<usize>; SIDE]; SIDE],
    pub score: u64,
    pub hand: [Option<Piece>; 3],
}
impl Board {
    pub fn fits(&self, p: Piece, r: i32, c: i32) -> bool {
        if !(0..SIDE as i32).contains(&r) || !(0..SIDE as i32).contains(&c) {
            return false;
        }
        p.cells(r as usize, c as usize)
            .all(|(y, x)| y < SIDE && x < SIDE && self.cells[y][x].is_none())
    }
    pub fn blocked(&self) -> bool {
        !self
            .hand
            .iter()
            .flatten()
            .any(|&p| (0..SIDE as i32).any(|r| (0..SIDE as i32).any(|c| self.fits(p, r, c))))
    }
    pub fn place(&mut self, slot: usize, r: i32, c: i32) -> bool {
        let Some(&Some(p)) = self.hand.get(slot) else {
            return false;
        };
        if !self.fits(p, r, c) {
            return false;
        }
        self.hand[slot] = None;
        for (y, x) in p.cells(r as usize, c as usize) {
            self.cells[y][x] = Some(p.color);
            self.score += 1;
        }
        // Keep the original rows-first behavior for intersecting clears.
        let mut lines = 0;
        for row in &mut self.cells {
            if row.iter().all(Option::is_some) {
                row.fill(None);
                lines += 1
            }
        }
        for x in 0..SIDE {
            if self.cells.iter().all(|row| row[x].is_some()) {
                for row in &mut self.cells {
                    row[x] = None
                }
                lines += 1
            }
        }
        self.score += lines * if lines > 1 { 20 } else { 10 };
        true
    }
}
pub fn progress(done: usize, total: usize) -> usize {
    (done * 100 + total / 2).checked_div(total).unwrap_or(0)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn piece(shape: usize) -> Piece {
        Piece { shape, color: 2 }
    }
    #[test]
    fn every_shape_respects_edges() {
        for (index, shape) in SHAPES.iter().enumerate() {
            let p = piece(index);
            let b = Board::default();
            let r = (SIDE - shape.len()) as i32;
            let c = (SIDE - shape[0].len()) as i32;
            assert!(b.fits(p, r, c));
            assert!(!b.fits(p, r + 1, c));
            assert!(!b.fits(p, r, c + 1));
            assert!(!b.fits(p, -1, 0));
            assert!(!b.fits(p, 0, -1));
        }
    }
    #[test]
    fn holes_are_free_but_occupied_cells_block() {
        let mut b = Board {
            hand: [Some(piece(9)), Some(piece(0)), None],
            ..Board::default()
        };
        b.cells[0][1] = Some(5);
        assert!(b.place(0, 0, 0));
        assert_eq!(b.cells[0][1], Some(5));
        assert!(!b.place(1, 0, 0));
        assert!(!b.place(0, 4, 4));
        assert_eq!(b.score, 4);
        assert!(b.hand[1].is_some());
    }
    #[test]
    fn two_lines_award_combo() {
        let mut b = Board::default();
        b.hand[2] = Some(piece(7));
        for row in &mut b.cells[6..] {
            row[..6].fill(Some(1))
        }
        assert!(b.place(2, 6, 6));
        assert_eq!(b.score, 44);
        assert_eq!(b.cells, Board::default().cells);
    }
    #[test]
    fn row_wins_intersection() {
        let mut b = Board::default();
        b.hand[0] = Some(piece(0));
        b.cells[0][1..].fill(Some(1));
        for row in &mut b.cells[1..] {
            row[0] = Some(2)
        }
        assert!(b.place(0, 0, 0));
        assert_eq!(b.score, 11);
        assert_eq!(b.cells[1][0], Some(2));
    }
    #[test]
    fn column_clear_and_last_move() {
        let mut b = Board::default();
        for row in &mut b.cells[..7] {
            row[3] = Some(1)
        }
        b.hand[0] = Some(piece(0));
        assert!(b.place(0, 7, 3));
        assert_eq!(b.score, 11);
        assert_eq!(b.cells, Board::default().cells);
        for (r, row) in b.cells.iter_mut().enumerate() {
            for (c, value) in row.iter_mut().enumerate() {
                if (r + c) % 2 == 0 {
                    *value = Some(3)
                }
            }
        }
        b.hand = [Some(piece(1)), Some(piece(2)), None];
        assert!(b.blocked());
        b.hand[2] = Some(piece(0));
        assert!(!b.blocked());
    }
    #[test]
    fn percentages_are_rounded_like_the_page() {
        assert_eq!(progress(1, 25), 4);
        assert_eq!(progress(2, 3), 67);
        assert_eq!(progress(1, 8), 13);
        assert_eq!(progress(0, 0), 0);
    }
}
