//! One CPU-only decoder, one outstanding request and a small LRU of GPU textures.
//! The renderer visits the selection first each frame. Keeping no queue behind it
//! gives new selections priority as soon as the current decode finishes.

use crate::catalog::Game;
use crate::paint::{Texture, filter};
use image::{ImageFormat, ImageReader, Limits, RgbaImage};
use raylib_sys as rl;
use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::BufReader;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError, TrySendError};
use std::thread;

const CAPACITY: usize = 24;
const MAX_FILE: u64 = 12 << 20;
const MAX_SIDE: u32 = 448;
const MAX_SHOTS: usize = 8;
const MAX_DIR_ENTRIES: usize = 32;

fn decode(path: &Path) -> Option<RgbaImage> {
    // Artwork may have changed since refresh. Refuse links, pipes and devices
    // without letting a blocking open tie up the one worker.
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
        .ok()?;
    let meta = file.metadata().ok()?;
    if !meta.is_file() || !(1..=MAX_FILE).contains(&meta.len()) {
        return None;
    }
    // Trust the bytes over an extension supplied by a package.
    let mut reader = ImageReader::new(BufReader::new(file))
        .with_guessed_format()
        .ok()?;
    if !matches!(
        reader.format()?,
        ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP
    ) {
        return None;
    }
    let mut limits = Limits::default();
    limits.max_alloc = Some(48 << 20);
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    reader.limits(limits);
    let img = reader.decode().ok()?;
    let pixels = if img.width() > MAX_SIDE || img.height() > MAX_SIDE {
        img.thumbnail(MAX_SIDE, MAX_SIDE).into_rgba8()
    } else {
        img.into_rgba8()
    };
    // An empty transparent placeholder is not printable artwork.
    pixels.pixels().any(|p| p.0[3] != 0).then_some(pixels)
}

fn screenshots(dir: &Path) -> Vec<PathBuf> {
    // Only the verified package's literal screenshots/ directory is eligible.
    // No recursion or sibling-package enumeration, even on a large player card.
    if !fs::symlink_metadata(dir).is_ok_and(|m| m.is_dir()) {
        return Vec::new();
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut paths: Vec<_> = entries
        .take(MAX_DIR_ENTRIES)
        .flatten()
        .filter(|entry| {
            !entry.file_name().as_encoded_bytes().starts_with(b".")
                && entry.file_type().is_ok_and(|t| t.is_file())
        })
        .map(|entry| entry.path())
        .filter(|path| {
            matches!(
                ImageFormat::from_path(path),
                Ok(ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP)
            )
        })
        .collect();
    paths.sort_unstable();
    paths.truncate(MAX_SHOTS);
    paths
}

fn first_image(paths: &[PathBuf], cancel: &AtomicBool) -> Option<RgbaImage> {
    for (index, path) in paths.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        if path.file_name().is_some_and(|name| name == "screenshots") {
            for shot in screenshots(path) {
                if cancel.load(Ordering::Relaxed) {
                    return None;
                }
                // A manifest may explicitly list the same screenshots.
                if !paths[..index].contains(&shot)
                    && let Some(image) = decode(&shot)
                {
                    return Some(image);
                }
            }
        } else if let Some(image) = decode(path) {
            return Some(image);
        }
    }
    None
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
    frame: u64,
    active: Option<usize>,
    visible: bool,
    cancelled: Arc<AtomicBool>,
    request: Option<SyncSender<Vec<PathBuf>>>,
    reply: Receiver<Option<RgbaImage>>,
}

impl Covers {
    pub fn new() -> Self {
        let (request, queue) = mpsc::sync_channel::<Vec<PathBuf>>(1);
        let (ready, reply) = mpsc::sync_channel(1);
        let cancelled = Arc::new(AtomicBool::new(false));
        let stop = cancelled.clone();
        let worker = thread::Builder::new()
            .name("museum-art".into())
            .spawn(move || {
                while let Ok(paths) = queue.recv() {
                    if ready.send(first_image(&paths, &stop)).is_err() {
                        break;
                    }
                }
            });
        Self {
            map: HashMap::with_capacity(CAPACITY),
            frame: 0,
            active: None,
            visible: false,
            cancelled,
            request: worker.is_ok().then_some(request),
            reply,
        }
    }

    fn put(&mut self, i: usize, art: Option<Texture>) {
        if self.map.len() >= CAPACITY
            && !self.map.contains_key(&i)
            && let Some((&key, _)) = self.map.iter().min_by_key(|(_, e)| e.last)
        {
            self.map.remove(&key);
        }
        // Cache failed attempts too. A bad package must not cost a decode every frame.
        self.map.insert(
            i,
            Entry {
                art,
                last: self.frame,
            },
        );
    }

    /// Called before BeginDrawing. Only this method and offline tour preloading
    /// can upload or evict a texture, so a draw can safely hold cached handles.
    pub fn advance(&mut self) {
        self.frame += 1;
        let Some(index) = self.active else { return };
        if !self.visible {
            self.cancelled.store(true, Ordering::Relaxed);
        }
        self.visible = false;
        match self.reply.try_recv() {
            Ok(data) => {
                self.active = None;
                if !self.cancelled.load(Ordering::Relaxed) {
                    self.put(index, data.and_then(upload));
                }
            }
            Err(TryRecvError::Disconnected) => {
                self.active = None;
                self.request = None;
            }
            Err(TryRecvError::Empty) => {}
        }
    }

    /// Capture/profile tools preload only the small, bundled gallery before frame 1.
    pub fn warm(&mut self, game: &Game) {
        if game.id.starts_with("tour:")
            && let Some(path) = &game.art
        {
            self.put(game.serial, decode(path).and_then(upload));
        }
    }

    /// False for both ready textures and a final printed label, including a
    /// package where every candidate image failed decoding.
    pub fn pending(&self, game: &Game) -> bool {
        self.request.is_some() && game.art.is_some() && !self.map.contains_key(&game.serial)
    }

    /// Fast scrolling keeps warmed neighbors visible without queuing I/O.
    pub fn cached(&self, game: &Game) -> Option<rl::Texture2D> {
        self.map
            .get(&game.serial)?
            .art
            .as_ref()
            .map(|texture| texture.0)
    }

    pub fn get(&mut self, game: &Game) -> Option<rl::Texture2D> {
        let path = game.art.as_ref()?;
        let i = game.serial;
        if let Some(e) = self.map.get_mut(&i) {
            e.last = self.frame;
            return e.art.as_ref().map(|t| t.0);
        }
        if let Some(index) = self.active {
            self.visible |= index == i;
        } else if self.pending(game) {
            let paths = std::iter::once(path)
                .chain(&game.alternative_art)
                .cloned()
                .collect();
            self.cancelled.store(false, Ordering::Relaxed);
            match self.request.as_ref()?.try_send(paths) {
                Ok(()) => {
                    self.active = Some(i);
                    self.visible = true;
                }
                Err(TrySendError::Disconnected(_)) => self.request = None,
                Err(TrySendError::Full(_)) => {}
            }
        }
        None
    }
}

impl Drop for Covers {
    fn drop(&mut self) {
        // Never hold up a handoff for disk I/O. The worker owns no GPU state,
        // observes cancellation between files and exits when its channel closes.
        self.cancelled.store(true, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;
    use std::time::Duration;

    struct Images(PathBuf);
    impl Images {
        fn new() -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let path = std::env::temp_dir().join(format!(
                "museum-art-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }

        fn write(&self, name: &str, format: ImageFormat, width: u32) -> PathBuf {
            let path = self.0.join(name);
            let image = image::RgbImage::from_pixel(width, 4, image::Rgb([40, 200, 130]));
            image.save_with_format(&path, format).unwrap();
            path
        }
    }
    impl Drop for Images {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn game(serial: usize) -> Game {
        Game {
            id: format!("org.example.g{serial}"),
            title: "Test".into(),
            subtitle: String::new(),
            platform: crate::catalog::Platform::Gbc,
            availability: crate::catalog::Availability::Ready,
            installed_at: 0,
            last_played_at: 0,
            art: Some(PathBuf::from(format!("{serial}.png"))),
            alternative_art: Vec::new(),
            serial,
        }
    }

    #[test]
    fn worker_chooses_cover_then_screenshot_then_icon_or_printed_label() {
        let images = Images::new();
        let screenshots = images.0.join("screenshots");
        fs::create_dir(&screenshots).unwrap();
        let mut g = game(1);
        let cover = images.write("cover.png", ImageFormat::Jpeg, 42);
        let icon = images.write("icon.png", ImageFormat::Png, 21);
        fs::write(screenshots.join("01.jpg"), b"broken").unwrap();
        let shot = images.write("screenshots/02.WEBP", ImageFormat::WebP, 33);
        let second = images.write("screenshots/03.jpeg", ImageFormat::Jpeg, 24);
        g.art = Some(cover.clone());
        g.alternative_art = vec![screenshots, icon.clone()];
        let width = || {
            let mut cache = Covers::new();
            assert!(cache.get(&g).is_none());
            assert!(cache.pending(&g));
            cache
                .reply
                .recv_timeout(Duration::from_secs(3))
                .unwrap()
                .map(|image| image.width())
        };
        assert_eq!(width(), Some(42));
        fs::write(cover, b"corrupt").unwrap();
        assert_eq!(width(), Some(33));
        fs::remove_file(shot).unwrap();
        assert_eq!(width(), Some(24));
        fs::remove_file(second).unwrap();
        assert_eq!(width(), Some(21));
        fs::remove_file(icon).unwrap();
        assert_eq!(width(), None);
    }

    #[test]
    fn refuses_unsupported_blank_oversized_and_linked_art() {
        let images = Images::new();
        let wrong = images.0.join("unsupported.png");
        fs::write(&wrong, b"GIF89a").unwrap();
        let blank = images.0.join("transparent.png");
        RgbaImage::new(4, 4).save(&blank).unwrap();
        let too_big = images.write("huge.jpg", ImageFormat::Png, 4097);
        let long = images.0.join("long.png");
        fs::File::create(&long)
            .unwrap()
            .set_len(MAX_FILE + 1)
            .unwrap();
        let valid = images.write("real.webp", ImageFormat::Png, 16);
        let link = images.0.join("link.png");
        std::os::unix::fs::symlink(&valid, &link).unwrap();
        for file in [wrong, blank, too_big, long, link] {
            assert!(decode(&file).is_none());
        }
        assert_eq!(decode(&valid).unwrap().width(), 16);
        let stop = AtomicBool::new(true);
        assert!(first_image(&[valid], &stop).is_none());
    }

    #[test]
    fn screenshot_discovery_is_flat_bounded_and_ignores_metadata_and_links() {
        let images = Images::new();
        let shots = images.0.join("screenshots");
        fs::create_dir(&shots).unwrap();
        let nested = shots.join("other");
        fs::create_dir(&nested).unwrap();
        fs::write(nested.join("01.jpg"), [1]).unwrap();
        fs::write(shots.join("._bad.jpeg"), [2]).unwrap();
        fs::write(shots.join("readme.txt"), [3]).unwrap();
        std::os::unix::fs::symlink(nested.join("01.jpg"), shots.join("link.png")).unwrap();
        assert!(screenshots(&shots).is_empty());
        for i in 0..MAX_DIR_ENTRIES * 2 {
            fs::write(shots.join(format!("{i:02}.PNG")), [4]).unwrap();
        }
        let paths = screenshots(&shots);
        assert_eq!(paths.len(), MAX_SHOTS);
        assert!(paths.is_sorted());
    }

    #[test]
    fn new_selection_does_not_wait_behind_a_page_of_old_requests() {
        let mut cache = Covers::new();
        // Hold the worker response manually to simulate a slow card without
        // involving any graphics API or wall-clock assertions.
        let (send, queue) = mpsc::sync_channel(6);
        let (ready, receive) = mpsc::sync_channel(1);
        cache.request = Some(send);
        cache.reply = receive;
        for i in 1..=1000 {
            assert!(cache.get(&game(i)).is_none());
        }
        assert_eq!(queue.try_recv().unwrap(), [PathBuf::from("1.png")]);
        assert!(queue.try_recv().is_err());
        cache.advance();
        let focused = game(2000);
        assert!(cache.get(&focused).is_none());
        assert!(cache.pending(&focused));
        cache.advance();
        assert!(cache.cancelled.load(Ordering::Relaxed));
        ready.send(None).unwrap();
        cache.advance();
        assert!(cache.pending(&game(1)), "a cancelled job may be retried");
        assert!(cache.get(&focused).is_none());
        assert_eq!(queue.try_recv().unwrap(), [PathBuf::from("2000.png")]);
        ready.send(None).unwrap();
        cache.advance();
        assert!(!cache.pending(&focused));
        assert!(cache.get(&focused).is_none());
        assert!(
            queue.try_recv().is_err(),
            "negative cache prevents repeat work"
        );
        let mut empty = game(3);
        empty.art = None;
        assert!(!cache.pending(&empty));
        assert!(cache.get(&empty).is_none());
        let _ = cache.get(&game(4));
        let cancelled = cache.cancelled.clone();
        drop(cache);
        assert!(cancelled.load(Ordering::Relaxed));
        assert!(ready.send(None).is_err());
    }

    #[test]
    fn a_missing_decoder_immediately_falls_back_to_printed_labels() {
        let mut cache = Covers::new();
        let (request, queue) = mpsc::sync_channel(1);
        cache.request = Some(request);
        drop(queue);
        let game = game(1);
        assert!(cache.get(&game).is_none());
        assert!(!cache.pending(&game));
    }

    #[test]
    fn cache_evicts_only_the_least_recently_used_entry() {
        let mut cache = Covers::new();
        for i in 1..=CAPACITY {
            cache.advance();
            cache.put(i, None);
        }
        cache.advance();
        let _ = cache.get(&game(1));
        cache.put(CAPACITY + 1, None);
        assert_eq!(cache.map.len(), CAPACITY);
        assert!(cache.pending(&game(2)));
        assert!(!cache.pending(&game(1)));
        cache.put(1, None);
        assert_eq!(cache.map.len(), CAPACITY);
    }

    #[test]
    fn assets_decode() {
        for f in ["assets/gallery/night.jpg", "assets/demo/star.png"] {
            let p = decode(Path::new(f)).unwrap();
            assert!(p.width() <= 448 && p.height() <= 448)
        }
        assert!(decode(Path::new("Cargo.toml")).is_none());
    }
}
