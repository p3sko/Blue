//! Champion, item, spell and rune pictures from Data Dragon: downloaded once to the cache by the worker, decoded by Windows (WIC) on the UI thread at the size drawn.
use std::collections::HashMap;
use std::path::PathBuf;
use windows::core::HSTRING;
use windows::Win32::Foundation::GENERIC_READ;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::*;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Icon {
    /// Data Dragon champion id ("MissFortune").
    Champ(String),
    Item(u32),
    /// Summoner spell image id ("SummonerFlash").
    Spell(String),
    /// Rune icon path from runesReforged ("perk-images/Styles/...png").
    Rune(String),
    /// Champion passive image, without ".png".
    Passive(String),
    Profile(u32),
    /// A champion's splash art, drawn as a wide banner: `size` is its width, the height is 14.5 % of it.
    Splash(String),
    /// A champion's tall loading-screen art: `size` is its width, as high as it is wide, its dark borders cut off.
    Loading(String),
    /// Any picture by address (Arena augments from CommunityDragon).
    Url(String),
}

impl Icon {
    fn parts(&self, version: &str) -> (String, String) {
        let cdn = "https://ddragon.leagueoflegends.com/cdn";
        match self {
            Icon::Champ(id) => (format!("{cdn}/{version}/img/champion/{id}.png"), format!("{version}/champ/{id}.png")),
            Icon::Item(id) => (format!("{cdn}/{version}/img/item/{id}.png"), format!("{version}/item/{id}.png")),
            Icon::Spell(id) => (format!("{cdn}/{version}/img/spell/{id}.png"), format!("{version}/spell/{id}.png")),
            Icon::Passive(id) => (format!("{cdn}/{version}/img/passive/{id}.png"), format!("{version}/passive/{id}.png")),
            Icon::Profile(id) => (format!("{cdn}/{version}/img/profileicon/{id}.png"), format!("{version}/profile/{id}.png")),
            Icon::Rune(path) => (format!("{cdn}/img/{path}"), format!("rune/{}", path.replace(['/', '\\'], "_"))),
            Icon::Splash(id) => (format!("{cdn}/img/champion/splash/{id}_0.jpg"), format!("splash/{id}.jpg")),
            Icon::Loading(id) => (format!("{cdn}/img/champion/loading/{id}_0.jpg"), format!("loading/{id}.jpg")),
            Icon::Url(u) => (u.clone(), format!("url/{}", u.rsplit('/').next().unwrap_or("x").replace(['?', '&', '='], "_"))),
        }
    }
    pub fn file(&self, version: &str) -> PathBuf { crate::net::dir().join("cache").join("img").join(self.parts(version).1) }

    /// Downloads the picture unless it is already on disk. Worker thread only: it waits on the network.
    pub fn fetch(&self, version: &str) {
        let f = self.file(version);
        if f.exists() { return; }
        let Ok(r) = crate::net::web().get(&self.parts(version).0).call() else { return };
        let mut bytes = Vec::new();
        if std::io::Read::read_to_end(&mut r.into_reader(), &mut bytes).is_ok() && (bytes.starts_with(b"\x89PNG") || bytes.starts_with(b"\xFF\xD8")) {
            let _ = std::fs::create_dir_all(f.parent().unwrap());
            // Written under a temporary name first, so the UI never decodes half a file.
            let tmp = f.with_extension("part");
            if std::fs::write(&tmp, &bytes).is_ok() { let _ = std::fs::rename(tmp, &f); }
        }
    }
}

/// A decoded picture, premultiplied BGRA, ready to draw.
pub struct Img { pub w: i32, pub h: i32, pub px: Vec<u32> }

pub struct Images { factory: Option<IWICImagingFactory>, cache: HashMap<(Icon, i32), Img>, asked: std::collections::HashSet<Icon>, fetcher: Option<std::sync::mpsc::Sender<(Icon, String)>>, version: String }

impl Default for Images {
    fn default() -> Self { Images { factory: None, cache: HashMap::new(), asked: Default::default(), fetcher: None, version: String::new() } }
}

/// Downloads at once for pictures the window asks for: a full grid arrives in about a second instead of one by one.
const WORKERS: usize = 6;

fn fetcher() -> std::sync::mpsc::Sender<(Icon, String)> {
    let (tx, rx) = std::sync::mpsc::channel::<(Icon, String)>();
    let rx = std::sync::Arc::new(std::sync::Mutex::new(rx));
    for _ in 0..WORKERS {
        let rx = rx.clone();
        std::thread::spawn(move || loop {
            let job = rx.lock().ok().and_then(|r| r.recv().ok());
            let Some((icon, version)) = job else { return };
            icon.fetch(&version);
            wake_soon();
        });
    }
    tx
}

/// Many pictures landing together cause one redraw, not one each: at most one wake per 120 ms.
pub fn wake_soon() {
    use std::sync::atomic::{AtomicBool, Ordering};
    static PENDING: AtomicBool = AtomicBool::new(false);
    if !PENDING.swap(true, Ordering::AcqRel) {
        std::thread::spawn(|| { std::thread::sleep(std::time::Duration::from_millis(120)); PENDING.store(false, Ordering::Release); crate::engine::wake(); });
    }
}

/// Downloads every picture the pages use (champions, shop items, spells, runes) in the background, a few at a time,
/// so pages open complete. `pause` is checked between pictures: no downloads while a game runs.
pub fn prefetch(icons: Vec<Icon>, version: String, pause: impl Fn() -> bool + Send + Sync + 'static) {
    let todo: Vec<Icon> = icons.into_iter().filter(|i| !i.file(&version).exists()).collect();
    if todo.is_empty() { return; }
    let queue = std::sync::Arc::new(std::sync::Mutex::new(todo));
    let pause = std::sync::Arc::new(pause);
    for _ in 0..4 {
        let (queue, version, pause) = (queue.clone(), version.clone(), pause.clone());
        std::thread::spawn(move || loop {
            while pause() { std::thread::sleep(std::time::Duration::from_secs(5)); }
            let Some(icon) = queue.lock().ok().and_then(|mut q| q.pop()) else { return };
            icon.fetch(&version);
        });
    }
}

impl Images {
    /// The picture at `size` pixels square, or None while it is not downloaded yet.
    pub fn get(&mut self, icon: &Icon, version: &str, size: i32) -> Option<&Img> {
        if self.version != version { self.version = version.to_string(); }
        let key = (icon.clone(), size);
        if !self.cache.contains_key(&key) {
            let file = icon.file(version);
            if !file.exists() {
                if !version.is_empty() && self.asked.insert(icon.clone()) { let _ = self.fetcher.get_or_insert_with(fetcher).send((icon.clone(), version.to_string())); }
                return None;
            }
            let img = self.decode(&file, size, match icon { Icon::Splash(_) => Some((0.145, 1.)), Icon::Loading(_) => Some((1., 1.1)), _ => None })?;
            // shortcut: never evicts; a few hundred small icons at most per session (about 1-2 MB). Add eviction if it ever grows.
            self.cache.insert(key.clone(), img);
        }
        self.cache.get(&key)
    }

    pub fn asked(&self) -> usize { self.asked.len() }

    /// Whether some asked-for picture is still not on disk.
    pub fn pending(&self) -> bool { self.asked.iter().any(|i| !i.file(&self.version).exists()) }

    /// Frees the decoded pictures, for when the menu closes: they come back from disk on the next open.
    pub fn clear(&mut self) { self.cache.clear(); self.cache.shrink_to_fit(); }

    /// The desktop wallpaper as 64 x 64 blurred colors, for the glass where Windows' transparency is off. None for a plain color.
    /// shortcut: one wallpaper, stretched over each screen; read each monitor's own if someone uses different ones.
    pub fn wallpaper(&mut self) -> Option<Vec<[f32; 3]>> {
        use windows::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETDESKWALLPAPER, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS};
        let mut name = [0u16; 260];
        unsafe { SystemParametersInfoW(SPI_GETDESKWALLPAPER, 260, Some(name.as_mut_ptr() as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)).ok()?; }
        let name = String::from_utf16_lossy(&name[..name.iter().position(|&c| c == 0).unwrap_or(0)]);
        if name.is_empty() { return None; }
        let copy = std::path::PathBuf::from(std::env::var("APPDATA").ok()?).join("Microsoft\\Windows\\Themes\\TranscodedWallpaper");
        let im = self.decode(&copy, 64, None).or_else(|| self.decode(std::path::Path::new(&name), 64, None))?;
        let mut px: Vec<[f32; 3]> = im.px.iter().map(|p| [16, 8, 0].map(|k| (p >> k & 255) as f32)).collect();
        for _ in 0..3 {
            px = (0..64 * 64i32).map(|i| {
                let mut sum = [0.; 3];
                for dy in -1..=1 { for dx in -1..=1 { let q = px[((i / 64 + dy).clamp(0, 63) * 64 + (i % 64 + dx).clamp(0, 63)) as usize]; for k in 0..3 { sum[k] += q[k] / 9.; } } }
                sum
            }).collect();
        }
        Some(px)
    }

    fn decode(&mut self, path: &std::path::Path, size: i32, crop: Option<(f32, f32)>) -> Option<Img> {
        if !path.exists() { return None; }
        unsafe {
            if self.factory.is_none() {
                let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                self.factory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok();
            }
            let f = self.factory.as_ref()?;
            let dec = f.CreateDecoderFromFilename(&HSTRING::from(path.as_os_str()), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand).ok()?;
            let frame = dec.GetFrame(0).ok()?;
            // Champion art keeps its proportions and shows the part a quarter down, where the face is; `crop` is height over width, then the zoom.
            let (mut sw, mut sh) = (0u32, 0u32);
            frame.GetSize(&mut sw, &mut sh).ok()?;
            let (full_w, full_h) = crop.map(|(_, z)| { let w = size as f32 * z; (w as i32, (w * sh as f32 / sw.max(1) as f32) as i32) }).unwrap_or((size, size));
            let w = size;
            let h = crop.map(|(k, _)| (size as f32 * k) as i32).unwrap_or(size);
            let scaler = f.CreateBitmapScaler().ok()?;
            scaler.Initialize(&frame, full_w as u32, full_h as u32, WICBitmapInterpolationModeHighQualityCubic).ok()?;
            let conv = f.CreateFormatConverter().ok()?;
            conv.Initialize(&scaler, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0., WICBitmapPaletteTypeCustom).ok()?;
            let crop = WICRect { X: (full_w - w) / 2, Y: (full_h - h).max(0) / 4, Width: w, Height: h.min(full_h) };
            let mut buf = vec![0u8; (w * crop.Height * 4) as usize];
            conv.CopyPixels(&crop, (w * 4) as u32, &mut buf).ok()?;
            Some(Img { w, h: crop.Height, px: buf.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect() })
        }
    }
}
