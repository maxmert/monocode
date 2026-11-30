//! The Mac's ear: the microphone through AVAudioEngine, and Apple's speech
//! recognizer on the device, so the audio never leaves the Mac.
//!
//! The first dictation asks for the microphone and for speech recognition.
//! The answers come back on another thread as [`Heard::Allowed`] or a
//! [`Problem`]; the composer then resumes the ear on the main thread. Each
//! microphone buffer goes to the recognizer and gives a level. The words
//! come back on the main queue.
use super::{Ear, Heard, Listening, Options, Problem};
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, Bool, NSObjectProtocol};
use objc2::{AnyThread, sel};
use objc2_avf_audio::{
    AVAudioApplication, AVAudioApplicationRecordPermission, AVAudioEngine, AVAudioPCMBuffer,
    AVAudioTime,
};
use objc2_foundation::{NSArray, NSError, NSString};
use objc2_speech::{
    SFSpeechAudioBufferRecognitionRequest, SFSpeechRecognitionResult, SFSpeechRecognitionTask,
    SFSpeechRecognitionTaskHint, SFSpeechRecognizer, SFSpeechRecognizerAuthorizationStatus,
};
use std::ptr::NonNull;

pub(super) fn listen(options: Options) -> Result<Listening, Problem> {
    let (tx, heard) = async_channel::unbounded();
    let mut ear = MacEar {
        options,
        tx,
        running: None,
    };
    let asking = ask()?;
    if asking {
        ear.request();
    } else {
        ear.begin()?;
    }
    Ok(Listening {
        ear: Box::new(ear),
        heard,
        asking,
    })
}

/// Whether the user still has to answer a prompt, or why not to listen.
fn ask() -> Result<bool, Problem> {
    let speech = unsafe { SFSpeechRecognizer::authorizationStatus() };
    if speech == SFSpeechRecognizerAuthorizationStatus::Denied
        || speech == SFSpeechRecognizerAuthorizationStatus::Restricted
    {
        return Err(Problem::Recognition);
    }
    let microphone = record_permission();
    if microphone == Some(AVAudioApplicationRecordPermission::Denied) {
        return Err(Problem::Microphone);
    }
    Ok(
        speech == SFSpeechRecognizerAuthorizationStatus::NotDetermined
            || microphone == Some(AVAudioApplicationRecordPermission::Undetermined),
    )
}

/// The microphone permission. Before macOS 14 there is no such query: the
/// first recording asks.
fn record_permission() -> Option<AVAudioApplicationRecordPermission> {
    AnyClass::get(c"AVAudioApplication")?;
    Some(unsafe { AVAudioApplication::sharedInstance().recordPermission() })
}

/// Asks for the microphone, then sends `Heard::Allowed` or the refusal.
fn ask_microphone(tx: async_channel::Sender<Heard>) {
    if record_permission() != Some(AVAudioApplicationRecordPermission::Undetermined) {
        let _ = tx.try_send(Heard::Allowed);
        return;
    }
    let answer = RcBlock::new(move |granted: Bool| {
        let _ = tx.try_send(if granted.as_bool() {
            Heard::Allowed
        } else {
            Heard::Failed(Problem::Microphone)
        });
    });
    unsafe { AVAudioApplication::requestRecordPermissionWithCompletionHandler(&answer) };
}

/// The microphone's level in `buffer`, 0 (quiet) to 1 (loud).
fn level(buffer: &AVAudioPCMBuffer) -> f32 {
    let frames = unsafe { buffer.frameLength() } as usize;
    let channels = unsafe { buffer.floatChannelData() };
    if channels.is_null() || frames == 0 {
        return 0.;
    }
    let samples = unsafe { std::slice::from_raw_parts((*channels).as_ptr(), frames) };
    let rms = (samples.iter().map(|s| s * s).sum::<f32>() / frames as f32).sqrt();
    // Only a dead microphone gives exact silence; a quiet room gives a
    // little noise, so it shows as the least level, not as none.
    if rms <= 0. {
        return 0.;
    }
    let db = 20. * rms.log10();
    ((db + 55.) / 45.).clamp(0.001, 1.)
}

/// A recognizer error as a problem, or none for a cancel.
fn problem(error: &NSError) -> Option<Problem> {
    let code = error.code();
    let domain = error.domain().to_string();
    match (domain.as_str(), code) {
        // The app cancelled or replaced the request.
        ("kAFAssistantErrorDomain", 203 | 216 | 301) => None,
        ("kAFAssistantErrorDomain", 1110) => Some(Problem::Other("no speech detected".into())),
        ("kAFAssistantErrorDomain", 1700) => Some(Problem::Recognition),
        _ => Some(Problem::Other(error.localizedDescription().to_string())),
    }
}

struct Running {
    engine: Retained<AVAudioEngine>,
    request: Retained<SFSpeechAudioBufferRecognitionRequest>,
    task: Retained<SFSpeechRecognitionTask>,
    _recognizer: Retained<SFSpeechRecognizer>,
    _tap: RcBlock<dyn Fn(NonNull<AVAudioPCMBuffer>, NonNull<AVAudioTime>)>,
    _handler: RcBlock<dyn Fn(*mut SFSpeechRecognitionResult, *mut NSError)>,
    listening: bool,
}

struct MacEar {
    options: Options,
    tx: async_channel::Sender<Heard>,
    running: Option<Running>,
}

impl MacEar {
    /// Asks for speech recognition, then the microphone.
    fn request(&self) {
        let tx = self.tx.clone();
        let after_speech = move |allowed: bool| {
            if allowed {
                ask_microphone(tx.clone());
            } else {
                let _ = tx.try_send(Heard::Failed(Problem::Recognition));
            }
        };
        if unsafe { SFSpeechRecognizer::authorizationStatus() }
            == SFSpeechRecognizerAuthorizationStatus::NotDetermined
        {
            let answer = RcBlock::new(move |status: SFSpeechRecognizerAuthorizationStatus| {
                after_speech(status == SFSpeechRecognizerAuthorizationStatus::Authorized)
            });
            unsafe { SFSpeechRecognizer::requestAuthorization(&answer) };
        } else {
            after_speech(true);
        }
    }

    /// Opens the microphone and starts to recognize.
    fn begin(&mut self) -> Result<(), Problem> {
        if self.running.is_some() {
            return Ok(());
        }
        unsafe {
            let recognizer = SFSpeechRecognizer::init(SFSpeechRecognizer::alloc())
                .ok_or(Problem::Unavailable)?;
            if !recognizer.isAvailable() {
                return Err(Problem::Unavailable);
            }
            if !recognizer.supportsOnDeviceRecognition() {
                let language = recognizer.locale().localeIdentifier().to_string();
                return Err(Problem::Language(language));
            }
            let request = SFSpeechAudioBufferRecognitionRequest::new();
            request.setShouldReportPartialResults(true);
            request.setRequiresOnDeviceRecognition(true);
            request.setTaskHint(SFSpeechRecognitionTaskHint::Dictation);
            if request.respondsToSelector(sel!(setAddsPunctuation:)) {
                request.setAddsPunctuation(true);
            }
            let hints: Vec<Retained<NSString>> = self
                .options
                .hints
                .iter()
                .map(|hint| NSString::from_str(hint))
                .collect();
            request.setContextualStrings(&NSArray::from_retained_slice(&hints));

            let engine = AVAudioEngine::new();
            let input = engine.inputNode();
            let format = input.outputFormatForBus(0);
            if format.sampleRate() <= 0. || format.channelCount() == 0 {
                return Err(Problem::NoAudio);
            }
            let tap_request = request.clone();
            let tx = self.tx.clone();
            let tap = RcBlock::new(
                move |buffer: NonNull<AVAudioPCMBuffer>, _: NonNull<AVAudioTime>| {
                    let buffer = buffer.as_ref();
                    tap_request.appendAudioPCMBuffer(buffer);
                    let _ = tx.try_send(Heard::Level(level(buffer)));
                },
            );
            input.installTapOnBus_bufferSize_format_block(
                0,
                1024,
                Some(&format),
                RcBlock::as_ptr(&tap),
            );
            engine.prepare();
            if let Err(error) = engine.startAndReturnError() {
                input.removeTapOnBus(0);
                return Err(Problem::Other(error.localizedDescription().to_string()));
            }
            let tx = self.tx.clone();
            let handler = RcBlock::new(
                move |result: *mut SFSpeechRecognitionResult, error: *mut NSError| {
                    if let Some(result) = result.as_ref() {
                        let text = result.bestTranscription().formattedString().to_string();
                        let _ = tx.try_send(Heard::Words {
                            text,
                            last: result.isFinal(),
                        });
                    } else if let Some(problem) = error.as_ref().and_then(problem) {
                        let _ = tx.try_send(Heard::Failed(problem));
                    }
                },
            );
            let task = recognizer.recognitionTaskWithRequest_resultHandler(&request, &handler);
            self.running = Some(Running {
                engine,
                request,
                task,
                _recognizer: recognizer,
                _tap: tap,
                _handler: handler,
                listening: true,
            });
        }
        Ok(())
    }

    /// Closes the microphone; the recognizer may still send words.
    fn close(running: &mut Running) {
        if running.listening {
            running.listening = false;
            unsafe {
                running.engine.stop();
                running.engine.inputNode().removeTapOnBus(0);
            }
        }
    }
}

impl Ear for MacEar {
    fn stop(&mut self) {
        if let Some(running) = &mut self.running {
            Self::close(running);
            unsafe { running.request.endAudio() };
        }
    }

    fn cancel(&mut self) {
        if let Some(mut running) = self.running.take() {
            Self::close(&mut running);
            unsafe { running.task.cancel() };
        }
    }

    fn resume(&mut self) {
        let result = match ask() {
            Ok(true) => {
                self.request();
                return;
            }
            Ok(false) => self.begin(),
            Err(problem) => Err(problem),
        };
        if let Err(problem) = result {
            let _ = self.tx.try_send(Heard::Failed(problem));
        }
    }
}

impl Drop for MacEar {
    fn drop(&mut self) {
        self.cancel();
    }
}
