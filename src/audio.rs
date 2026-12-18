use cpal::{traits::*, Device, Stream};
use std::{
    collections::VecDeque,
    sync::{
        atomic::{AtomicU32, Ordering::Relaxed},
        Arc, Mutex,
    },
};
pub type Devices = Vec<(String, Device)>;
pub fn devices() -> [Devices; 2] {
    let host = cpal::default_host();
    [
        host.input_devices().ok().map(|d| d.collect::<Vec<_>>()),
        host.output_devices().ok().map(|d| d.collect::<Vec<_>>()),
    ]
    .map(|list| {
        list.unwrap_or_default()
            .into_iter()
            .filter_map(|d| Some((d.name().ok()?, d)))
            .collect()
    })
}
pub static GAIN: AtomicU32 = AtomicU32::new(100);
pub static DISTORTION: AtomicU32 = AtomicU32::new(0);

fn distort(sample: f32, drive: f32) -> f32 {
    if drive == 0.0 {
        return sample;
    }
    let x = sample.clamp(-1., 1.);
    x * (1. + drive) / (1. + drive * x.abs())
}

#[test]
fn distortion_limits() {
    assert_eq!(distort(1.5, 0.), 1.5);
    assert_eq!(distort(0., 392.), 0.);
    assert!(distort(0.1, 392.) > distort(0.1, 50.));
    assert_eq!(distort(-7., 392.), -1.);
    assert_eq!(distort(7., 392.), 1.);
}

pub static ECHO: AtomicU32 = AtomicU32::new(0);
pub static CLARITY: AtomicU32 = AtomicU32::new(0);
pub static PEAK: AtomicU32 = AtomicU32::new(0);
pub static FAILED: AtomicU32 = AtomicU32::new(0);
pub fn start(
    mic: &Device,
    out: &Device,
    monitor: bool,
) -> Result<[Stream; 2], Box<dyn std::error::Error>> {
    let a = mic.default_input_config()?;
    let b = out.default_output_config()?;
    if [a.sample_format(), b.sample_format()]
        .iter()
        .any(|f| *f != cpal::SampleFormat::F32)
    {
        return Err("Select a shared-mode Windows audio device.".into());
    }
    let (ic, oc) = (a.channels() as usize, b.channels() as usize);
    let (ir, or) = (a.sample_rate().0, b.sample_rate().0);
    let cap = or as usize / 10;
    let q = Arc::new(Mutex::new(VecDeque::<f32>::with_capacity(cap)));
    let r = q.clone();
    let mut delay = vec![0.; ir as usize / 4];
    let mut pos = 0;
    let mut voice = crate::voice::Voice::new(ir);
    let mut low = 0.;
    let mut phase = 0;
    let mut prev = 0.;
    let volume = if cfg!(test) {
        0.0
    } else if monitor {
        0.2
    } else {
        1.0
    };
    let err = |_| FAILED.store(1, Relaxed);
    let input = mic.build_input_stream(
        &a.config(),
        move |data: &[f32], _| {
            let preset = crate::voice::PRESET.load(Relaxed);
            let gain = GAIN.load(Relaxed) as f32 / 100.;
            let amount = DISTORTION.load(Relaxed) as f32 / 100.;
            let drive = 8. * amount * amount;
            let wet = ECHO.load(Relaxed) as f32 / 100.;
            let boost = CLARITY.load(Relaxed) as f32;
            let mut peak = 0f32;
            let mut buf = q.lock().unwrap();
            for frame in data.chunks_exact(ic) {
                let x = frame.iter().sum::<f32>() / ic as f32;
                let x = voice.process(x, preset);
                low += 0.25 * (x - low);
                let dry = distort((x + boost * (x - low)) * gain, drive);
                let y = (dry + wet * delay[pos]).clamp(-1., 1.);
                delay[pos] = (dry + 0.3 * delay[pos]).clamp(-1., 1.);
                pos = (pos + 1) % delay.len();
                peak = peak.max(y.abs());
                phase += or;
                while phase >= ir {
                    phase -= ir;
                    if buf.len() == cap {
                        buf.pop_front();
                    }
                    buf.push_back(y + (prev - y) * phase as f32 / or as f32);
                }
                prev = y;
            }
            PEAK.fetch_max((peak * 100.) as u32, Relaxed);
        },
        err,
        None,
    )?;
    let output = out.build_output_stream(
        &b.config(),
        move |data: &mut [f32], _| {
            let mut buf = r.lock().unwrap();
            let mut sound = crate::board::PLAY.try_lock().ok();
            let level = crate::board::VOL.load(Relaxed) as f32 / 100.;
            for frame in data.chunks_exact_mut(oc) {
                let fx = sound
                    .as_mut()
                    .and_then(|g| g.as_mut())
                    .map_or(0., |p| p.sample(monitor as usize, or));
                frame.fill(
                    (buf.pop_front().unwrap_or_default() + fx * level).clamp(-1., 1.) * volume,
                )
            }
        },
        err,
        None,
    )?;
    input.play()?;
    output.play()?;
    Ok([input, output])
}

#[test]
#[ignore = "Requires a SteelSeries mic and VB-CABLE"]
fn cable_smoke_test() {
    let [inputs, outputs] = devices();
    let mic = inputs.iter().find(|d| d.0.contains("SteelSeries")).unwrap();
    let cable = outputs.iter().find(|d| d.0.contains("CABLE In")).unwrap();
    println!("{} -> {}", mic.0, cable.0);
    let _streams = start(&mic.1, &cable.1, false).unwrap();
    let phones = outputs
        .iter()
        .find(|d| d.0.contains("SteelSeries"))
        .unwrap();
    println!("Monitoring on {}", phones.0);
    let _preview = start(&mic.1, &phones.1, true).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(800));
    assert_eq!(FAILED.load(Relaxed), 0);
}
