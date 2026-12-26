//! Offline text to speech with the built-in Windows voices (SAPI).
//!
//! No internet, no cloud service, no console window. On Windows this calls
//! the local SAPI COM objects directly and writes a WAV file. Other systems
//! return an empty voice list and a clear message.

use std::path::Path;

#[derive(Clone, Debug)]
pub struct Voice {
    pub id: String,
    pub name: String,
}

/// True when offline text to speech is available on this system.
pub fn available() -> bool {
    cfg!(windows)
}

#[cfg(windows)]
mod win {
    use super::Voice;
    use std::path::Path;
    use windows::core::{Interface, HSTRING, PCWSTR};
    use windows::Win32::Foundation::TRUE;
    use windows::Win32::Media::Speech::{
        ISpObjectToken, ISpObjectTokenCategory, ISpStream, ISpVoice, SpFileStream, SpObjectTokenCategory,
        SpVoice, SPFM_CREATE_ALWAYS, SPF_IS_NOT_XML,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_APARTMENTTHREADED,
    };

    fn com_init() -> bool {
        let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        // S_OK or S_FALSE means COM is ready; RPC_E_CHANGED_MODE means it was
        // already initialized with another mode, which still works.
        hr.is_ok() || hr.0 == 0x80010106u32 as i32
    }

    fn category() -> windows::core::Result<ISpObjectTokenCategory> {
        unsafe {
            let cat: ISpObjectTokenCategory = CoCreateInstance(&SpObjectTokenCategory, None, CLSCTX_ALL)?;
            cat.SetId(
                &HSTRING::from("HKEY_LOCAL_MACHINE\\SOFTWARE\\Microsoft\\Speech\\Voices"),
                TRUE,
            )?;
            Ok(cat)
        }
    }

    /// Guess a friendly voice name from its token id, used as a fallback when
    /// the token does not carry a plain name value.
    fn pretty_name(id: &str) -> String {
        let last = id.rsplit('\\').next().unwrap_or(id);
        let cleaned = last.replace('_', " ");
        let cleaned = cleaned.split(' ').filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
        if cleaned.is_empty() {
            "Windows voice".into()
        } else {
            cleaned
        }
    }

    fn token_name(tok: &ISpObjectToken, id: &str) -> String {
        let raw = unsafe { tok.GetStringValue(PCWSTR::null()) }
            .ok()
            .map(|p| unsafe { p.to_string() }.unwrap_or_default())
            .unwrap_or_default();
        let raw = raw.trim().to_string();
        if raw.is_empty() {
            pretty_name(id)
        } else {
            raw
        }
    }

    pub fn list_voices() -> Vec<Voice> {
        if !com_init() {
            return Vec::new();
        }
        let mut out = Vec::new();
        let result = (|| -> windows::core::Result<()> {
            let cat = category()?;
            let tokens = unsafe { cat.EnumTokens(PCWSTR::null(), PCWSTR::null())? };
            loop {
                let mut item: Option<ISpObjectToken> = None;
                let mut fetched = 0u32;
                let hr = unsafe { tokens.Next(1, &mut item, Some(&mut fetched)) };
                if hr.is_err() || fetched == 0 {
                    break;
                }
                if let Some(tok) = item {
                    let id = unsafe { tok.GetId() }
                        .map(|p| unsafe { p.to_string() }.unwrap_or_default())
                        .unwrap_or_default();
                    if !id.is_empty() {
                        let name = token_name(&tok, &id);
                        out.push(Voice { id, name });
                    }
                }
            }
            Ok(())
        })();
        let _ = result;
        unsafe { CoUninitialize() };
        out
    }

    pub fn synthesize(text: &str, voice_id: Option<&str>, rate: i32, out: &Path) -> Result<(), String> {
        if text.trim().is_empty() {
            return Err("Type some text before making a voice.".into());
        }
        if !com_init() {
            return Err("Windows speech is not available on this system.".into());
        }
        let result = (|| -> windows::core::Result<()> {
            unsafe {
                let voice: ISpVoice = CoCreateInstance(&SpVoice, None, CLSCTX_ALL)?;
                if let Some(id) = voice_id {
                    let cat = category()?;
                    let tokens = cat.EnumTokens(PCWSTR::null(), PCWSTR::null())?;
                    loop {
                        let mut item: Option<ISpObjectToken> = None;
                        let mut fetched = 0u32;
                        let hr = tokens.Next(1, &mut item, Some(&mut fetched));
                        if hr.is_err() || fetched == 0 {
                            break;
                        }
                        if let Some(tok) = item {
                            if let Ok(pid) = tok.GetId() {
                                let s = pid.to_string().unwrap_or_default();
                                if s == id {
                                    let _ = voice.SetVoice(&tok);
                                    break;
                                }
                            }
                        }
                    }
                }
                let stream: ISpStream = CoCreateInstance(&SpFileStream, None, CLSCTX_ALL)?;
                let path_w = HSTRING::from(out.to_string_lossy().as_ref());
                stream.BindToFile(&path_w, SPFM_CREATE_ALWAYS, None, None, 0)?;
                let unk = stream.cast::<windows::core::IUnknown>()?;
                voice.SetOutput(&unk, TRUE)?;
                voice.SetRate(rate.clamp(-10, 10))?;
                voice.Speak(&HSTRING::from(text), SPF_IS_NOT_XML.0 as u32, None)?;
                voice.WaitUntilDone(120_000)?;
                stream.Close()?;
            }
            Ok(())
        })();
        unsafe { CoUninitialize() };
        result.map_err(|e| format!("Windows speech failed: {e}"))
    }
}

/// List the installed Windows voices.
pub fn list_voices() -> Vec<Voice> {
    #[cfg(windows)]
    {
        win::list_voices()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

/// Make a WAV file from text with a Windows voice. Blocking: call it on a
/// worker thread.
pub fn synthesize(text: &str, voice_id: Option<&str>, rate: i32, out: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        win::synthesize(text, voice_id, rate, out)
    }
    #[cfg(not(windows))]
    {
        let _ = (text, voice_id, rate, out);
        Err("Text to speech uses the built-in Windows voices. It is only available on Windows.".into())
    }
}
