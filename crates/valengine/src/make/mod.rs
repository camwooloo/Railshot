//! Not in the original: writes the files that the game reads, so that places and things of one's own can be played with it.
pub mod bot;
pub mod hits;
pub mod map;
pub mod pack;
pub mod weapon;

/// The other side of `assets::reader::FileReader`.
#[derive(Default)]
pub struct Writer(pub Vec<u8>);

impl Writer {
    pub fn one<T: bytemuck::NoUninit>(&mut self, v: T) -> &mut Self {
        self.0.extend(bytemuck::bytes_of(&v));
        self
    }
    pub fn int(&mut self, v: usize) -> &mut Self {
        self.one(v as i32)
    }
    pub fn flag(&mut self, v: bool) -> &mut Self {
        self.one(i32::from(v))
    }
    pub fn many<T: bytemuck::NoUninit>(&mut self, all: &[T]) -> &mut Self {
        self.0.extend(bytemuck::cast_slice(all));
        self
    }
    /// The count, and then all of them.
    pub fn list<T: bytemuck::NoUninit>(&mut self, all: &[T]) -> &mut Self {
        self.int(all.len()).many(all)
    }
    pub fn text(&mut self, t: &str) -> &mut Self {
        self.list(t.as_bytes())
    }
}
