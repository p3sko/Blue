//! Blue's voice: Windows' own speech engine (SAPI) in-process, so it costs no download and almost no memory.
use std::sync::mpsc::{channel, Sender};
use windows::core::HSTRING;
use windows::Win32::Media::Speech::*;
use windows::Win32::System::Com::*;

pub enum Say { Line(String), Volume(u16), Stop }

pub fn spawn() -> Sender<Say> {
    let (tx, rx) = channel::<Say>();
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let Ok(voice) = CoCreateInstance::<_, ISpVoice>(&SpVoice, None, CLSCTX_ALL) else { return };
        let _ = voice.SetRate(1);
        // An English Windows would read French with an English voice: take a French one (LCID 40C) when installed.
        if let Ok(cat) = CoCreateInstance::<_, ISpObjectTokenCategory>(&SpObjectTokenCategory, None, CLSCTX_ALL) {
            if cat.SetId(SPCAT_VOICES, false).is_ok() {
                let want = if crate::i18n::english() { windows::core::w!("Language=409") } else { windows::core::w!("Language=40C") };
                if let Ok(list) = cat.EnumTokens(want, None) {
                    let mut tok: Option<ISpObjectToken> = None;
                    let _ = list.Next(1, &mut tok, None);
                    if let Some(t) = &tok { let _ = voice.SetVoice(t); }
                }
            }
        }
        for msg in rx {
            match msg {
                // Queued, not cut: two warnings close together are both heard.
                Say::Line(t) => { let _ = voice.Speak(&HSTRING::from(&*crate::i18n::tr(&t)), SPF_ASYNC.0 as u32, None); }
                Say::Volume(v) => { let _ = voice.SetVolume(v.min(100)); }
                Say::Stop => { let _ = voice.Speak(&HSTRING::new(), (SPF_ASYNC.0 | SPF_PURGEBEFORESPEAK.0) as u32, None); }
            }
        }
    });
    tx
}
