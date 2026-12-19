//! One CPU decoder, a small queue and an LRU of GPU textures. All texture
//! uploads happen between frames so no draw references an evicted texture.
use crate::catalog::Game;
use crate::paint::{Texture, filter};
use image::{ImageReader, Limits, RgbaImage};
use raylib_sys as rl;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::thread;

const CAPACITY: usize = 24;
fn decode(path: &Path) -> Option<RgbaImage> {
    let meta = path.metadata().ok()?;
    if !meta.is_file() || meta.len() > 12 * 1024 * 1024 {
        return None;
    }
    let mut reader = ImageReader::open(path).ok()?.with_guessed_format().ok()?;
    let mut limits = Limits::default();
    limits.max_alloc = Some(48 * 1024 * 1024);
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    reader.limits(limits);
    let img = reader.decode().ok()?;
    if img.width() > 448 || img.height() > 448 {
        Some(img.thumbnail(448, 448).into_rgba8())
    } else {
        Some(img.into_rgba8())
    }
}
fn upload(mut p: RgbaImage) -> Option<Texture> {
    let image = rl::Image {
        width: p.width() as i32,
        height: p.height() as i32,
        mipmaps: 1,
        format: rl::PixelFormat::PIXELFORMAT_UNCOMPRESSED_R8G8B8A8 as i32,
        data: p.as_mut_ptr().cast(),
    };
    let t = unsafe { rl::LoadTextureFromImage(image) };
    if t.id == 0 {
        return None;
    }
    filter(t);
    Some(Texture(t))
}
struct Entry {
    art: Option<Texture>,
    last: u64,
}
pub struct Covers {
    map: HashMap<usize, Entry>,
    pending: HashSet<usize>,
    serial: u64,
    request: Option<SyncSender<(usize, PathBuf)>>,
    reply: Receiver<(usize, Option<RgbaImage>)>,
    worker: Option<thread::JoinHandle<()>>,
}
impl Covers {
    pub fn new() -> Self {
        let (request, queue) = mpsc::sync_channel::<(usize, PathBuf)>(5);
        let (ready, reply) = mpsc::channel();
        let worker = thread::spawn(move || {
            while let Ok((index, path)) = queue.recv() {
                if ready.send((index, decode(&path))).is_err() {
                    break;
                }
            }
        });
        Self {
            map: HashMap::new(),
            pending: HashSet::new(),
            serial: 0,
            request: Some(request),
            reply,
            worker: Some(worker),
        }
    }
    fn put(&mut self, i: usize, art: Option<Texture>) {
        if self.map.len() >= CAPACITY
            && let Some((&key, _)) = self.map.iter().min_by_key(|(_, e)| e.last)
        {
            self.map.remove(&key);
        }
        self.map.insert(
            i,
            Entry {
                art,
                last: self.serial,
            },
        );
    }
    pub fn advance(&mut self) {
        self.serial += 1;
        if let Ok((i, data)) = self.reply.try_recv() {
            self.pending.remove(&i);
            self.put(i, data.and_then(upload));
        }
    }
    pub fn warm(&mut self, game: &Game) {
        if let Some(path) = &game.art {
            self.put(game.serial, decode(path).and_then(upload))
        }
    }
    pub fn get(&mut self, game: &Game) -> Option<rl::Texture2D> {
        let path = game.art.as_ref()?;
        let i = game.serial;
        if let Some(e) = self.map.get_mut(&i) {
            e.last = self.serial;
            return e.art.as_ref().map(|t| t.0);
        }
        if !self.pending.contains(&i)
            && self.pending.len() < 6
            && self.request.as_ref()?.try_send((i, path.clone())).is_ok()
        {
            self.pending.insert(i);
        }
        None
    }
}
impl Drop for Covers {
    fn drop(&mut self) {
        self.request.take();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn assets_decode() {
        for f in ["assets/gallery/night.jpg", "assets/demo/star.png"] {
            let p = decode(Path::new(f)).unwrap();
            assert!(p.width() <= 448 && p.height() <= 448)
        }
        assert!(decode(Path::new("Cargo.toml")).is_none());
    }
}
