use std::{
    fs,
    path::{Path, PathBuf},
    sync::{atomic::AtomicU32, Mutex},
};
use symphonia::core::{audio::SampleBuffer, errors::Error, io::MediaSourceStream, probe::Hint};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
pub static VOL: AtomicU32 = AtomicU32::new(50);
pub struct Clip {
    rate: u32,
    pcm: Vec<f32>,
}
fn decode(path: &Path) -> Result<Clip> {
    let f = fs::File::open(path)?;
    if f.metadata()?.len() > 32 * 1024 * 1024 {
        return Err("Choose a file under 32 MB.".into());
    }
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|v| v.to_str()) {
        hint.with_extension(ext);
    }
    let stream = MediaSourceStream::new(Box::new(f), Default::default());
    let mut reader = symphonia::default::get_probe()
        .format(&hint, stream, &Default::default(), &Default::default())?
        .format;
    let track = reader.default_track().ok_or("Missing audio track")?;
    let mut codec =
        symphonia::default::get_codecs().make(&track.codec_params, &Default::default())?;
    let mut pcm = Vec::new();
    let mut rate = 0;
    loop {
        let p = match reader.next_packet() {
            Ok(p) => p,
            Err(Error::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(e) => return Err(e.into()),
        };
        let data = codec.decode(&p)?;
        let spec = *data.spec();
        rate = spec.rate;
        let n = spec.channels.count();
        if n == 0 || rate == 0 || rate > 192000 || data.capacity() > 1_000_000 {
            return Err("Unsupported audio format".into());
        }
        let mut samples = SampleBuffer::<f32>::new(data.capacity() as u64, spec);
        samples.copy_interleaved_ref(data);
        pcm.extend(
            samples
                .samples()
                .chunks_exact(n)
                .map(|f| f.iter().sum::<f32>() / n as f32),
        );
        if pcm.len() > rate as usize * 60 {
            return Err("Choose a sound up to 60 seconds long.".into());
        }
    }
    if pcm.is_empty() {
        return Err("Empty recording".into());
    }
    Ok(Clip { rate, pcm })
}
pub struct Playing {
    clip: Clip,
    pos: [f64; 2],
    pub slot: usize,
}
pub static PLAY: Mutex<Option<Playing>> = Mutex::new(None);
pub fn stop() {
    *PLAY.lock().unwrap() = None;
}
pub fn tick(live: bool, monitor: bool) {
    let mut guard = PLAY.lock().unwrap();
    if let Some(p) = guard.as_ref() {
        let done = |i: usize| p.pos[i] >= p.clip.pcm.len() as f64;
        if (!live || done(0)) && (!monitor || done(1)) {
            *guard = None;
        }
    }
}
impl Playing {
    pub fn sample(&mut self, output: usize, rate: u32) -> f32 {
        let pos = &mut self.pos[output];
        let idx = *pos as usize;
        let Some(&a) = self.clip.pcm.get(idx) else {
            return 0.;
        };
        let b = self.clip.pcm.get(idx + 1).copied().unwrap_or(a);
        let y = a + (b - a) * pos.fract() as f32;
        *pos += self.clip.rate as f64 / rate as f64;
        y
    }
}
pub struct Board {
    pub page: usize,
    pub pads: Vec<Option<PathBuf>>,
    dir: PathBuf,
}
impl Board {
    pub fn load() -> Self {
        let dir =
            PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("Micc/Sounds");
        Self::from_dir(dir)
    }
    fn from_dir(dir: PathBuf) -> Self {
        let mut pads = vec![None; 24];
        for file in fs::read_dir(&dir).into_iter().flatten().flatten() {
            let path = file.path();
            if !path.is_file() {
                continue;
            }
            if let Some(i) = path
                .file_name()
                .and_then(|s| s.to_str())
                .and_then(|s| s.split_once('_'))
                .and_then(|(i, _)| i.parse::<usize>().ok())
                .filter(|i| *i < 24)
            {
                pads[i] = Some(path);
            }
        }
        Self { page: 0, pads, dir }
    }
    pub fn add(&mut self, i: usize, path: &Path) -> Result<()> {
        decode(path)?;
        fs::create_dir_all(&self.dir)?;
        let dest = self.dir.join(format!(
            "{i}_{}",
            path.file_name()
                .ok_or("Missing filename")?
                .to_string_lossy()
        ));
        if path != dest {
            fs::copy(path, &dest)?;
        }
        if self.pads[i].as_ref().is_some_and(|p| *p != dest) {
            self.remove(i)?;
        }
        self.pads[i] = Some(dest);
        Ok(())
    }
    pub fn remove(&mut self, i: usize) -> Result<()> {
        if let Some(path) = &self.pads[i] {
            if path.exists() {
                fs::remove_file(path)?;
            }
        }
        self.pads[i] = None;
        Ok(())
    }
    pub fn play(&self, i: usize) -> Result<()> {
        let clip = decode(self.pads[i].as_ref().ok_or("Add a sound first.")?)?;
        *PLAY.lock().unwrap() = Some(Playing {
            clip,
            pos: [0.; 2],
            slot: i,
        });
        Ok(())
    }
}
#[test]
fn separate_outputs() {
    let mut p = Playing {
        clip: Clip {
            rate: 24000,
            pcm: vec![0., 1.],
        },
        pos: [0.; 2],
        slot: 0,
    };
    assert_eq!(p.sample(0, 48000), 0.);
    assert_eq!(p.sample(0, 48000), 0.5);
    assert_eq!(p.sample(1, 24000), 0.);
    assert_eq!(p.sample(1, 24000), 1.);
    assert_eq!(p.sample(1, 24000), 0.);
}

pub fn join_monitor() {
    if let Some(p) = PLAY.lock().unwrap().as_mut() {
        p.pos[1] = p.pos[0];
    }
}
#[test]
fn import_reload_play_remove() -> Result<()> {
    let root = std::env::temp_dir().join(format!("micc-pad-{}", std::process::id()));
    fs::create_dir_all(&root)?;
    let mp3 = root.join("silence.mp3");
    let mut frame = vec![0u8; 417];
    frame[..4].copy_from_slice(&[0xff, 0xfb, 0x90, 0x00]);
    fs::write(&mp3, frame.repeat(8))?;
    let dir = root.join("pads");
    let mut board = Board::from_dir(dir.clone());
    board.add(23, &mp3)?;
    let mut saved = Board::from_dir(dir);
    saved.play(23)?;
    assert!(PLAY.lock().unwrap().as_ref().unwrap().clip.pcm.len() > 1000);
    stop();
    saved.remove(23)?;
    assert!(mp3.exists());
    fs::remove_file(mp3)?;
    fs::remove_dir(root.join("pads"))?;
    fs::remove_dir(root)?;
    Ok(())
}
#[test]
#[ignore = "Requires the Windows Media sample"]
fn wav_sample() {
    assert!(decode(Path::new(r"C:\Windows\Media\Alarm01.wav"))
        .unwrap()
        .pcm
        .iter()
        .any(|v| v.abs() > 0.01));
}
