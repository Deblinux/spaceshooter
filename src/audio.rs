//! Effetti sonori sintetizzati via codice (nessun file esterno).
//!
//! Su Linux i suoni vengono generati in memoria come PCM e riprodotti da un
//! piccolo mixer che parla con ALSA. La libreria `libasound.so.2` viene caricata
//! a runtime (dlopen): niente pacchetti `-dev` per compilare e, se ALSA o la
//! scheda audio non sono disponibili, il gioco semplicemente resta muto.
//! Su altre piattaforme il modulo e' una versione muta con la stessa API.

#[derive(Clone, Copy)]
pub enum Sfx {
    Shoot,
    Missile,
    Explosion,
    BigExplosion,
    Hurt,
    ShieldHit,
    PowerUp,
    Bomb,
    Warning,
    LevelComplete,
    BossDown,
}

pub use imp::Audio;

#[cfg(target_os = "linux")]
mod imp {
    use std::f32::consts::TAU;
    use std::ffi::{c_char, c_int, c_long, c_uint, c_ulong, c_void, CString};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use std::thread;
    use std::time::{Duration, Instant};

    use super::Sfx;

    const RATE: u32 = 44_100;
    const CHUNK_FRAMES: usize = 512;
    const MAX_VOICES: usize = 24;
    const MASTER_GAIN: f32 = 0.9;

    const ALL: [Sfx; 11] = [
        Sfx::Shoot,
        Sfx::Missile,
        Sfx::Explosion,
        Sfx::BigExplosion,
        Sfx::Hurt,
        Sfx::ShieldHit,
        Sfx::PowerUp,
        Sfx::Bomb,
        Sfx::Warning,
        Sfx::LevelComplete,
        Sfx::BossDown,
    ];

    // -----------------------------------------------------------------------
    // Sintesi
    // -----------------------------------------------------------------------

    /// Rumore bianco deterministico (xorshift).
    struct Noise(u32);

    impl Noise {
        fn next(&mut self) -> f32 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 17;
            self.0 ^= self.0 << 5;
            (self.0 as f32 / u32::MAX as f32) * 2.0 - 1.0
        }
    }

    /// Oscillatore a fase continua (permette sweep di frequenza senza click).
    #[derive(Default)]
    struct Osc(f32);

    impl Osc {
        fn tick(&mut self, freq: f32) -> f32 {
            self.0 = (self.0 + freq / RATE as f32).fract();
            self.0
        }
    }

    fn sine(p: f32) -> f32 {
        (p * TAU).sin()
    }

    fn square(p: f32) -> f32 {
        if p < 0.5 {
            1.0
        } else {
            -1.0
        }
    }

    fn saw(p: f32) -> f32 {
        2.0 * p - 1.0
    }

    /// Genera `duration` secondi di campioni; la closure riceve (tempo, progresso 0..1).
    fn render(duration: f32, mut f: impl FnMut(f32, f32) -> f32) -> Vec<f32> {
        let n = (duration * RATE as f32) as usize;
        (0..n)
            .map(|i| {
                let t = i as f32 / RATE as f32;
                // Attacco brevissimo per evitare click all'inizio.
                (f(t, t / duration) * (t * 500.0).min(1.0)).clamp(-1.0, 1.0)
            })
            .collect()
    }

    /// Sequenza di note: `notes` = (frequenza, istante di inizio in secondi).
    /// Restituisce la nota attiva e il tempo trascorso dal suo inizio.
    fn note_at(notes: &[(f32, f32)], t: f32) -> Option<(f32, f32)> {
        notes
            .iter()
            .rev()
            .find(|(_, start)| t >= *start)
            .map(|(f, start)| (*f, t - start))
    }

    fn synth(sfx: Sfx) -> Vec<f32> {
        let mut osc = Osc::default();
        let mut osc2 = Osc::default();
        let mut noise = Noise(0x1234_5678);
        let mut low = 0.0_f32;
        match sfx {
            Sfx::Shoot => render(0.09, |_, p| {
                square(osc.tick(900.0 - 600.0 * p)) * 0.2 * (1.0 - p)
            }),
            Sfx::Missile => render(0.28, |_, p| {
                low += 0.2 * (noise.next() - low);
                low * 1.1 * (1.0 - p).powi(2)
            }),
            Sfx::Explosion => render(0.4, |_, p| {
                low += (0.25 - 0.18 * p) * (noise.next() - low);
                (low * 0.9 + sine(osc.tick(90.0 - 50.0 * p)) * 0.3) * (1.0 - p).powi(2)
            }),
            Sfx::BigExplosion => render(1.1, |_, p| {
                low += (0.15 - 0.12 * p) * (noise.next() - low);
                (low * 1.2 + sine(osc.tick(60.0 - 30.0 * p)) * 0.35) * (1.0 - p).powi(2)
            }),
            Sfx::Hurt => render(0.4, |_, p| {
                (saw(osc.tick(260.0 - 200.0 * p)) * 0.4 + noise.next() * 0.2) * (1.0 - p)
            }),
            Sfx::ShieldHit => render(0.25, |_, p| {
                sine(osc.tick(1400.0 - 600.0 * p)) * 0.45 * (1.0 - p).powi(2)
            }),
            Sfx::PowerUp => {
                let notes = [(523.0, 0.0), (659.0, 0.08), (784.0, 0.16), (1047.0, 0.24)];
                render(0.36, |t, p| {
                    let (f, dt) = note_at(&notes, t).unwrap_or((523.0, 0.0));
                    square(osc.tick(f)) * 0.22 * (1.0 - 0.5 * (dt / 0.08).min(1.0)) * (1.0 - p * 0.3)
                })
            }
            Sfx::Bomb => render(0.75, |_, p| {
                low += 0.3 * (noise.next() - low);
                (sine(osc.tick(150.0 + 1500.0 * p * p)) * 0.35 + low * 0.9) * (1.0 - p)
            }),
            Sfx::Warning => render(1.2, |_, p| {
                let seg = (p * 6.0) as usize;
                let freq = if (seg / 2) % 2 == 0 { 660.0 } else { 440.0 };
                let gate = if seg % 2 == 0 { 1.0 } else { 0.0 };
                square(osc.tick(freq)) * 0.2 * gate
            }),
            // Livello completato: breve arpeggio ascendente con nota finale tenuta.
            Sfx::LevelComplete => {
                let notes = [
                    (523.0, 0.0),
                    (659.0, 0.13),
                    (784.0, 0.26),
                    (1047.0, 0.39),
                    (1319.0, 0.52),
                ];
                render(1.15, |t, p| {
                    let (f, dt) = note_at(&notes, t).unwrap_or((523.0, 0.0));
                    let decay = if f > 1300.0 { (1.0 - (dt / 0.6)).max(0.0) } else { (1.0 - dt / 0.2).max(0.3) };
                    (square(osc.tick(f)) * 0.14 + sine(osc2.tick(f * 2.0)) * 0.12) * decay * (1.0 - p * 0.2)
                })
            }
            // Boss sconfitto: grande esplosione seguita da una breve fanfara.
            Sfx::BossDown => {
                let notes = [(392.0, 0.75), (523.0, 0.95), (659.0, 1.15), (784.0, 1.35)];
                render(2.1, |t, p| {
                    low += (0.14 - 0.1 * p) * (noise.next() - low);
                    let boom = (low * 1.2 + sine(osc.tick(55.0 - 25.0 * p)) * 0.35) * (1.0 - (t / 0.9).min(1.0)).powi(2);
                    let fanfare = match note_at(&notes, t) {
                        Some((f, dt)) => {
                            (square(osc2.tick(f)) * 0.13 + sine(osc2.tick(f)) * 0.05)
                                * (1.0 - (dt / 0.7).min(1.0) * 0.6)
                        }
                        None => 0.0,
                    };
                    (boom + fanfare) * (1.0 - p * 0.3)
                })
            }
        }
    }

    fn to_pcm(samples: &[f32]) -> Vec<i16> {
        samples.iter().map(|s| (s * i16::MAX as f32) as i16).collect()
    }

    fn volume(sfx: Sfx) -> f32 {
        match sfx {
            Sfx::Shoot => 0.35,
            Sfx::Missile => 0.5,
            Sfx::Explosion => 0.6,
            Sfx::BigExplosion | Sfx::Bomb | Sfx::BossDown => 0.8,
            Sfx::Hurt | Sfx::Warning => 0.7,
            Sfx::ShieldHit | Sfx::PowerUp | Sfx::LevelComplete => 0.6,
        }
    }

    /// Intervallo minimo tra due riproduzioni dello stesso suono.
    fn min_gap(sfx: Sfx) -> f64 {
        match sfx {
            Sfx::Shoot => 0.07,
            Sfx::Explosion => 0.05,
            _ => 0.0,
        }
    }

    // -----------------------------------------------------------------------
    // ALSA caricata a runtime
    // -----------------------------------------------------------------------

    type OpenFn = unsafe extern "C" fn(*mut *mut c_void, *const c_char, c_int, c_int) -> c_int;
    type ParamsFn =
        unsafe extern "C" fn(*mut c_void, c_int, c_int, c_uint, c_uint, c_int, c_uint) -> c_int;
    type WriteFn = unsafe extern "C" fn(*mut c_void, *const c_void, c_ulong) -> c_long;
    type RecoverFn = unsafe extern "C" fn(*mut c_void, c_int, c_int) -> c_int;
    type CloseFn = unsafe extern "C" fn(*mut c_void) -> c_int;

    const SND_PCM_STREAM_PLAYBACK: c_int = 0;
    const SND_PCM_FORMAT_S16_LE: c_int = 2;
    const SND_PCM_ACCESS_RW_INTERLEAVED: c_int = 3;
    const LATENCY_US: c_uint = 60_000;

    struct Alsa {
        lib: *mut c_void,
        pcm: *mut c_void,
        writei: WriteFn,
        recover: RecoverFn,
        close: CloseFn,
    }

    macro_rules! load_fn {
        ($lib:expr, $name:literal, $ty:ty) => {{
            let sym = libc::dlsym($lib, concat!($name, "\0").as_ptr() as *const c_char);
            if sym.is_null() {
                libc::dlclose($lib);
                return None;
            }
            std::mem::transmute::<*mut c_void, $ty>(sym)
        }};
    }

    impl Alsa {
        /// Apre il dispositivo ALSA (stereo, 16 bit, 44.1 kHz). `None` se la libreria,
        /// una funzione o il dispositivo non sono disponibili.
        ///
        /// SAFETY: le firme dichiarate sopra corrispondono a quelle di alsa-lib.
        unsafe fn open() -> Option<Alsa> {
            let mut lib = std::ptr::null_mut();
            for name in [&b"libasound.so.2\0"[..], &b"libasound.so\0"[..]] {
                lib = libc::dlopen(name.as_ptr() as *const c_char, libc::RTLD_NOW);
                if !lib.is_null() {
                    break;
                }
            }
            if lib.is_null() {
                return None;
            }

            let open: OpenFn = load_fn!(lib, "snd_pcm_open", OpenFn);
            let set_params: ParamsFn = load_fn!(lib, "snd_pcm_set_params", ParamsFn);
            let writei: WriteFn = load_fn!(lib, "snd_pcm_writei", WriteFn);
            let recover: RecoverFn = load_fn!(lib, "snd_pcm_recover", RecoverFn);
            let close: CloseFn = load_fn!(lib, "snd_pcm_close", CloseFn);

            let device = std::env::var("SPACESHOOTER_ALSA_DEVICE").unwrap_or_else(|_| "default".to_string());
            let Ok(device) = CString::new(device) else {
                libc::dlclose(lib);
                return None;
            };

            let mut pcm: *mut c_void = std::ptr::null_mut();
            if open(&mut pcm, device.as_ptr(), SND_PCM_STREAM_PLAYBACK, 0) < 0 || pcm.is_null() {
                libc::dlclose(lib);
                return None;
            }
            let err = set_params(
                pcm,
                SND_PCM_FORMAT_S16_LE,
                SND_PCM_ACCESS_RW_INTERLEAVED,
                2,
                RATE,
                1,
                LATENCY_US,
            );
            if err < 0 {
                close(pcm);
                libc::dlclose(lib);
                return None;
            }
            Some(Alsa {
                lib,
                pcm,
                writei,
                recover,
                close,
            })
        }

        /// Scrive tutto il buffer interleaved, recuperando dagli underrun.
        fn write_all(&self, buf: &[i16]) -> bool {
            let frames = buf.len() / 2;
            let mut done = 0;
            let mut failures = 0;
            while done < frames {
                // SAFETY: `buf` e' valido per `frames * 2` campioni e `pcm` e' aperto.
                let n = unsafe {
                    (self.writei)(
                        self.pcm,
                        buf.as_ptr().add(done * 2) as *const c_void,
                        (frames - done) as c_ulong,
                    )
                };
                if n > 0 {
                    done += n as usize;
                    failures = 0;
                    continue;
                }
                failures += 1;
                if failures > 8 {
                    return false;
                }
                if n < 0 {
                    // SAFETY: `pcm` e' aperto; `n` e' il codice d'errore restituito da alsa.
                    let rc = unsafe { (self.recover)(self.pcm, n as c_int, 1) };
                    if rc < 0 {
                        return false;
                    }
                }
            }
            true
        }
    }

    impl Drop for Alsa {
        fn drop(&mut self) {
            // SAFETY: `pcm` e `lib` sono validi e non vengono piu' usati dopo.
            unsafe {
                (self.close)(self.pcm);
                libc::dlclose(self.lib);
            }
        }
    }

    // -----------------------------------------------------------------------
    // Mixer + thread audio
    // -----------------------------------------------------------------------

    struct Voice {
        data: Arc<Vec<i16>>,
        pos: usize,
        gain: f32,
    }

    struct Shared {
        voices: Mutex<Vec<Voice>>,
        alive: AtomicBool,
    }

    fn mix(shared: &Shared, out: &mut [i16]) {
        let frames = out.len() / 2;
        let mut acc = [0_i32; CHUNK_FRAMES];
        {
            let mut voices = shared.voices.lock().unwrap_or_else(|e| e.into_inner());
            for v in voices.iter_mut() {
                let n = (v.data.len() - v.pos).min(frames);
                for (i, a) in acc.iter_mut().take(n).enumerate() {
                    *a += (v.data[v.pos + i] as f32 * v.gain * MASTER_GAIN) as i32;
                }
                v.pos += n;
            }
            voices.retain(|v| v.pos < v.data.len());
        }
        for i in 0..frames {
            let s = acc[i].clamp(i16::MIN as i32, i16::MAX as i32) as i16;
            out[2 * i] = s;
            out[2 * i + 1] = s;
        }
    }

    fn audio_thread(shared: Arc<Shared>) {
        // SAFETY: vedi `Alsa::open`.
        let Some(pcm) = (unsafe { Alsa::open() }) else {
            eprintln!("audio: ALSA non disponibile, il gioco resta muto");
            return;
        };
        shared.alive.store(true, Ordering::Relaxed);

        let mut buf = vec![0_i16; CHUNK_FRAMES * 2];
        let chunk_time = Duration::from_secs_f32(CHUNK_FRAMES as f32 / RATE as f32);
        loop {
            let start = Instant::now();
            mix(&shared, &mut buf);
            if !pcm.write_all(&buf) {
                break;
            }
            // Dispositivi non bloccanti (es. "null"): evita di girare a vuoto.
            if start.elapsed() < chunk_time / 4 {
                thread::sleep(chunk_time / 2);
            }
        }
        shared.alive.store(false, Ordering::Relaxed);
        shared.voices.lock().unwrap_or_else(|e| e.into_inner()).clear();
        eprintln!("audio: dispositivo non piu' utilizzabile, audio disattivato");
    }

    pub struct Audio {
        shared: Arc<Shared>,
        samples: Vec<Arc<Vec<i16>>>,
        last_play: [f64; ALL.len()],
        epoch: Instant,
        muted: bool,
    }

    impl Audio {
        /// Sintetizza i suoni e avvia il thread audio. Con `SPACESHOOTER_MUTE`
        /// impostata l'audio non viene inizializzato affatto.
        pub fn load() -> Self {
            let shared = Arc::new(Shared {
                voices: Mutex::new(Vec::new()),
                alive: AtomicBool::new(false),
            });
            let samples = ALL
                .iter()
                .map(|&sfx| Arc::new(to_pcm(&synth(sfx))))
                .collect();

            if std::env::var_os("SPACESHOOTER_MUTE").is_none() {
                let worker = Arc::clone(&shared);
                let spawned = thread::Builder::new()
                    .name("audio".to_string())
                    .spawn(move || audio_thread(worker));
                if spawned.is_err() {
                    eprintln!("audio: impossibile avviare il thread audio");
                }
            }

            Self {
                shared,
                samples,
                last_play: [f64::MIN; ALL.len()],
                epoch: Instant::now(),
                muted: false,
            }
        }

        /// `true` se il dispositivo audio e' stato aperto con successo.
        pub fn is_available(&self) -> bool {
            self.shared.alive.load(Ordering::Relaxed)
        }

        pub fn play(&mut self, sfx: Sfx) {
            if self.muted || !self.is_available() {
                return;
            }
            let idx = sfx as usize;
            let now = self.epoch.elapsed().as_secs_f64();
            if now - self.last_play[idx] < min_gap(sfx) {
                return;
            }
            self.last_play[idx] = now;
            let mut voices = self.shared.voices.lock().unwrap_or_else(|e| e.into_inner());
            if voices.len() >= MAX_VOICES {
                voices.remove(0);
            }
            voices.push(Voice {
                data: Arc::clone(&self.samples[idx]),
                pos: 0,
                gain: volume(sfx),
            });
        }

        pub fn toggle_mute(&mut self) {
            self.muted = !self.muted;
        }

        pub fn is_muted(&self) -> bool {
            self.muted
        }
    }
}

#[cfg(not(target_os = "linux"))]
mod imp {
    use super::Sfx;

    /// Versione muta per le piattaforme senza backend audio: stessa API.
    pub struct Audio {
        muted: bool,
    }

    impl Audio {
        pub fn load() -> Self {
            Self { muted: false }
        }

        pub fn is_available(&self) -> bool {
            false
        }

        pub fn play(&mut self, _sfx: Sfx) {}

        pub fn toggle_mute(&mut self) {
            self.muted = !self.muted;
        }

        pub fn is_muted(&self) -> bool {
            self.muted
        }
    }
}
