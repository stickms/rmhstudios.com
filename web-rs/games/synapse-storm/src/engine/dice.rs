//! The draws a puzzle is made of: `SeededRNG` for a match, `Math.random` alone. Both are one stream of numbers in
//! [0, 1) with the same sums on top.

pub struct Dice<'a>(pub &'a mut dyn FnMut() -> f64);

impl Dice<'_> {
    pub fn draw(&mut self) -> f64 {
        (self.0)()
    }

    pub fn int(&mut self, min: i32, max: i32) -> i32 {
        (self.draw() * f64::from(max - min + 1)).floor() as i32 + min
    }

    pub fn coin(&mut self) -> bool {
        self.draw() > 0.5
    }

    pub fn pick<T: Copy>(&mut self, items: &[T]) -> T {
        items[(self.draw() * items.len() as f64).floor() as usize]
    }

    /// Fisher and Yates, from the end.
    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            let j = (self.draw() * (i + 1) as f64).floor() as usize;
            items.swap(i, j);
        }
    }
}
