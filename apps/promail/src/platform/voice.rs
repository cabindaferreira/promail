//! Promail: Windows' own voice reading a message out (`Services::speak`): nothing leaves the
//! computer. A sentence at a time, on a thread of its own: making one takes a moment the window
//! would stand still for.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};

use promail_ui_egui::Speech;
use windows::Foundation::TypedEventHandler;
use windows::Media::Core::MediaSource;
use windows::Media::Playback::MediaPlayer;
use windows::Media::SpeechSynthesis::{SpeechSynthesizer, VoiceInformation};
use windows::core::HSTRING;

struct Sentence {
    n: u64,
    text: String,
    lang: String,
    rate: f32,
}

#[derive(Default)]
pub struct Voice {
    to: Option<Sender<Option<Sentence>>>,
    /// The sentence wanted now, by number: one made for an older is left.
    wanted: Arc<AtomicU64>,
    /// The number of the last one that ended, or why it couldn't be read.
    ended: Arc<Mutex<(u64, Option<String>)>>,
}

impl Voice {
    pub fn speak(&mut self, text: &str, lang: &str, rate: f32) -> Result<(), String> {
        let n = self.wanted.fetch_add(1, Ordering::SeqCst) + 1;
        let mut s = Some(Sentence { n, text: text.into(), lang: lang.into(), rate });
        // (Started when first used, and again if it ended.)
        for _ in 0..2 {
            if self.to.is_none() {
                self.to = Some(self.start().map_err(|e| e.to_string())?);
            }
            let Some(to) = &self.to else { break };
            match to.send(s.take()) {
                Ok(()) => return Ok(()),
                Err(back) => {
                    s = back.0;
                    self.to = None;
                }
            }
        }
        Err(promail_engine::model::say("Não foi possível ligar a voz do Windows.").into())
    }

    pub fn state(&self) -> Speech {
        let e = self.ended.lock().unwrap_or_else(PoisonError::into_inner);
        match &*e {
            (n, _) if *n != self.wanted.load(Ordering::SeqCst) => Speech::Speaking,
            (_, Some(why)) => Speech::Failed(why.clone()),
            _ => Speech::Ended,
        }
    }

    pub fn stop(&mut self) {
        if let Some(to) = &self.to {
            self.wanted.fetch_add(1, Ordering::SeqCst);
            // Gone already: silent.
            let _ = to.send(None);
        }
    }

    fn start(&self) -> std::io::Result<Sender<Option<Sentence>>> {
        let (to, from) = channel::<Option<Sentence>>();
        let (wanted, ended) = (self.wanted.clone(), self.ended.clone());
        std::thread::Builder::new().name("voice".into()).spawn(move || {
            let mut playing: Option<MediaPlayer> = None;
            while let Ok(next) = from.recv() {
                if let Some(p) = playing.take() {
                    // One that ended has nothing to pause.
                    let _ = p.Pause();
                    let _ = p.Close();
                }
                let Some(s) = next.filter(|s| s.n == wanted.load(Ordering::SeqCst)) else { continue };
                match read_out(&s, &ended) {
                    Ok(p) => {
                        if s.n == wanted.load(Ordering::SeqCst) && p.Play().is_err() {
                            end(&ended, s.n, Some(promail_engine::model::say("Não foi possível usar o som deste computador.").into()));
                        }
                        playing = Some(p);
                    }
                    Err(why) => end(&ended, s.n, Some(why)),
                }
            }
        })?;
        Ok(to)
    }
}

fn end(ended: &Mutex<(u64, Option<String>)>, n: u64, why: Option<String>) {
    let mut e = ended.lock().unwrap_or_else(PoisonError::into_inner);
    // A player ending late says nothing of the sentence after it.
    if n >= e.0 {
        *e = (n, why);
    }
}

/// A voice installed for `lang`: Portugal's before Brazil's.
fn voice(lang: &str) -> windows::core::Result<Option<VoiceInformation>> {
    let mut best: Option<(bool, VoiceInformation)> = None;
    for v in SpeechSynthesizer::AllVoices()? {
        let of = v.Language()?.to_string().to_lowercase();
        if of.split('-').next() != Some(lang) {
            continue;
        }
        let first = of == "pt-pt";
        if best.as_ref().is_none_or(|(b, _)| first && !b) {
            best = Some((first, v));
        }
    }
    Ok(best.map(|(_, v)| v))
}

fn read_out(s: &Sentence, ended: &Arc<Mutex<(u64, Option<String>)>>) -> Result<MediaPlayer, String> {
    let none = || {
        let name = match s.lang.as_str() {
            "en" => promail_engine::model::say("inglês"),
            "fr" => promail_engine::model::say("francês"),
            "es" => promail_engine::model::say("espanhol"),
            _ => promail_engine::model::say("português"),
        };
        promail_engine::model::sayf!("O Windows deste computador não tem uma voz em {name}. Para a instalar: Definições do Windows › Hora e idioma › Voz › Adicionar vozes, e escolha {name}." => "This computer's Windows has no {name} voice. To install one: Windows Settings › Time & language › Speech › Add voices, and choose {name}."
        )
    };
    let failed =
        |e: windows::core::Error| promail_engine::model::sayf!("A voz do Windows não funcionou: {}" => "Windows' voice didn't work: {}", e.message());
    let v = voice(&s.lang).map_err(failed)?.ok_or_else(none)?;
    let made = || -> windows::core::Result<MediaPlayer> {
        let synth = SpeechSynthesizer::new()?;
        synth.SetVoice(&v)?;
        synth.Options()?.SetSpeakingRate(f64::from(s.rate.clamp(0.5, 3.0)))?;
        let stream = synth.SynthesizeTextToStreamAsync(&HSTRING::from(s.text.as_str()))?.join()?;
        let kind = stream.ContentType()?;
        let player = MediaPlayer::new()?;
        // Not the keyboard's play key's, nor the media flyout's.
        player.CommandManager()?.SetIsEnabled(false)?;
        let (n, over) = (s.n, ended.clone());
        player.MediaEnded(&TypedEventHandler::new(move |_, _| {
            end(&over, n, None);
            Ok(())
        }))?;
        let over = ended.clone();
        player.MediaFailed(&TypedEventHandler::new(move |_, _| {
            end(&over, n, Some(promail_engine::model::say("Não foi possível usar o som deste computador.").into()));
            Ok(())
        }))?;
        player.SetSource(&MediaSource::CreateFromStream(&stream, &kind)?)?;
        Ok(player)
    };
    made().map_err(failed)
}
