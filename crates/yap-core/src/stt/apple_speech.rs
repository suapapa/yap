use super::config::normalize_stt_language;
use super::{SttConfig, SttProvider, TranscriptEvent};
use crate::audio::encode_wav_pcm16;
use crate::error::AppError;
use async_trait::async_trait;
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AppleSpeechAuthorizationStatus {
    Authorized,
    NotDetermined,
    Denied,
    Restricted,
    Unsupported,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AppleSpeechAvailability {
    pub platform_supported: bool,
    pub authorization_status: AppleSpeechAuthorizationStatus,
    pub locale: Option<String>,
    pub recognizer_available: Option<bool>,
    pub ready: bool,
    pub issue_message: Option<String>,
}

/// Maps a configured STT language (such as ISO-639-1 `"ko"` or `"zh"`) to a
/// region-qualified locale identifier suitable for macOS `SFSpeechRecognizer`.
/// Returns `None` for automatic detection (uses system default locale).
pub fn apple_locale_for_language(language: Option<&str>) -> Option<String> {
    let normalized = normalize_stt_language(language)?;
    let lower = normalized.replace('_', "-").to_ascii_lowercase();
    let mapped = match lower.as_str() {
        "ko" => "ko-KR",
        "en" => "en-US",
        "ja" => "ja-JP",
        "zh" | "zh-hans" | "zh-cn" | "cmn-hans-cn" => "zh-CN",
        "zh-hant" | "zh-tw" | "cmn-hant-tw" => "zh-TW",
        "zh-hk" | "yue" => "zh-HK",
        "es" => "es-ES",
        "fr" => "fr-FR",
        "de" => "de-DE",
        "pt" => "pt-BR",
        "ru" => "ru-RU",
        "it" => "it-IT",
        "nl" => "nl-NL",
        "ar" => "ar-SA",
        "hi" => "hi-IN",
        "th" => "th-TH",
        "vi" => "vi-VN",
        "tr" => "tr-TR",
        "pl" => "pl-PL",
        "uk" => "uk-UA",
        "id" => "id-ID",
        "ms" => "ms-MY",
        "sv" => "sv-SE",
        "da" => "da-DK",
        "fi" => "fi-FI",
        "no" | "nb" => "nb-NO",
        "cs" => "cs-CZ",
        "el" => "el-GR",
        "he" => "he-IL",
        "hu" => "hu-HU",
        "ro" => "ro-RO",
        "ca" => "ca-ES",
        "hr" => "hr-HR",
        "sk" => "sk-SK",
        _ => return Some(normalized.replace('_', "-")),
    };
    Some(mapped.to_string())
}

pub fn check_apple_speech_availability(language: Option<&str>) -> AppleSpeechAvailability {
    #[cfg(target_os = "macos")]
    {
        macos::check_availability(language)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = language;
        AppleSpeechAvailability {
            platform_supported: false,
            authorization_status: AppleSpeechAuthorizationStatus::Unsupported,
            locale: None,
            recognizer_available: None,
            ready: false,
            issue_message: Some("Apple Speech is only available on macOS".to_string()),
        }
    }
}

pub struct AppleSpeechProvider {
    config: SttConfig,
    pcm_samples: Vec<i16>,
}

impl Default for AppleSpeechProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl AppleSpeechProvider {
    pub fn new() -> Self {
        Self {
            config: SttConfig::default(),
            pcm_samples: Vec::new(),
        }
    }
}

#[async_trait]
impl SttProvider for AppleSpeechProvider {
    async fn connect(&mut self, config: &SttConfig) -> Result<(), AppError> {
        self.config = config.clone();
        self.pcm_samples.clear();
        let avail = check_apple_speech_availability(config.language.as_deref());
        if !avail.platform_supported {
            return Err(AppError::Stt(avail.issue_message.unwrap_or_else(|| {
                "Apple Speech is not supported on this platform".into()
            })));
        }
        if avail.authorization_status == AppleSpeechAuthorizationStatus::NotDetermined {
            #[cfg(target_os = "macos")]
            macos::request_authorization();
        }
        Ok(())
    }

    async fn send_audio(&mut self, chunk: &[u8]) -> Result<(), AppError> {
        for &pair in chunk.as_chunks::<2>().0 {
            self.pcm_samples.push(i16::from_le_bytes(pair));
        }
        Ok(())
    }

    async fn recv_transcript(&mut self) -> Result<Option<TranscriptEvent>, AppError> {
        Ok(None)
    }

    async fn disconnect(&mut self) -> Result<Option<String>, AppError> {
        if self.pcm_samples.is_empty() {
            return Ok(Some(String::new()));
        }
        #[cfg(target_os = "macos")]
        {
            let wav = encode_wav_pcm16(&self.pcm_samples, self.config.sample_rate.max(16000));
            let lang = self.config.language.clone();
            let text =
                tokio::task::spawn_blocking(move || macos::transcribe_wav(&wav, lang.as_deref()))
                    .await
                    .map_err(|e| AppError::Stt(format!("Apple Speech task failed: {e}")))??;
            Ok(Some(text))
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = encode_wav_pcm16(&self.pcm_samples, self.config.sample_rate.max(16000));
            Err(AppError::Stt(
                "Apple Speech is only available on macOS".into(),
            ))
        }
    }

    fn name(&self) -> &str {
        "Apple Speech"
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use super::{
        apple_locale_for_language, AppleSpeechAuthorizationStatus, AppleSpeechAvailability,
    };
    use crate::error::AppError;
    use block2::RcBlock;
    use objc2::msg_send;
    use objc2::runtime::{AnyClass, AnyObject, Bool};
    use std::ffi::{CStr, CString};
    use std::sync::mpsc;
    use std::time::Duration;

    /// # Safety
    ///
    /// Caller must invoke inside an autorelease pool. Returns null if Foundation is unavailable.
    unsafe fn nsstring(s: &str) -> *mut AnyObject {
        let Some(cls) = AnyClass::get(c"NSString") else {
            return std::ptr::null_mut();
        };
        let c = CString::new(s).unwrap_or_default();
        // SAFETY: `cls` is a valid Objective-C class; `c` outlives the message send.
        msg_send![cls, stringWithUTF8String: c.as_ptr()]
    }

    /// # Safety
    ///
    /// `obj` must be a valid `NSString*` or null. Must run inside an autorelease pool.
    unsafe fn from_nsstring(obj: *mut AnyObject) -> Option<String> {
        if obj.is_null() {
            return None;
        }
        // SAFETY: `obj` is a non-null NSString; UTF8String is valid for the pool lifetime.
        let ptr: *const std::os::raw::c_char = msg_send![obj, UTF8String];
        if ptr.is_null() {
            return None;
        }
        Some(CStr::from_ptr(ptr).to_string_lossy().into_owned())
    }

    pub fn request_authorization() {
        // SAFETY: All ObjC messaging stays within the autorelease pool closure.
        objc2::rc::autoreleasepool(|_| unsafe {
            let Some(cls) = AnyClass::get(c"SFSpeechRecognizer") else {
                return;
            };
            let (tx, rx) = mpsc::channel::<isize>();
            let block = RcBlock::new(move |status: isize| {
                let _ = tx.send(status);
            });
            let _: () = msg_send![cls, requestAuthorization: &*block];
            let _ = rx.recv_timeout(Duration::from_secs(10));
        });
    }

    pub fn check_availability(language: Option<&str>) -> AppleSpeechAvailability {
        // SAFETY: All ObjC messaging stays within the autorelease pool closure.
        objc2::rc::autoreleasepool(|_| unsafe {
            let Some(cls) = AnyClass::get(c"SFSpeechRecognizer") else {
                return AppleSpeechAvailability {
                    platform_supported: false,
                    authorization_status: AppleSpeechAuthorizationStatus::Unsupported,
                    locale: None,
                    recognizer_available: Some(false),
                    ready: false,
                    issue_message: Some("Speech framework not available".into()),
                };
            };

            let status_raw: isize = msg_send![cls, authorizationStatus];
            let status = match status_raw {
                0 => AppleSpeechAuthorizationStatus::NotDetermined,
                1 => AppleSpeechAuthorizationStatus::Denied,
                2 => AppleSpeechAuthorizationStatus::Restricted,
                3 => AppleSpeechAuthorizationStatus::Authorized,
                _ => AppleSpeechAuthorizationStatus::Unsupported,
            };

            let recognizer: *mut AnyObject =
                if let Some(locale_id) = apple_locale_for_language(language) {
                    let Some(locale_cls) = AnyClass::get(c"NSLocale") else {
                        return AppleSpeechAvailability {
                            platform_supported: false,
                            authorization_status: AppleSpeechAuthorizationStatus::Unsupported,
                            locale: None,
                            recognizer_available: Some(false),
                            ready: false,
                            issue_message: Some("NSLocale unavailable".into()),
                        };
                    };
                    let ns_id = nsstring(&locale_id);
                    let locale: *mut AnyObject =
                        msg_send![locale_cls, localeWithLocaleIdentifier: ns_id];
                    let alloc: *mut AnyObject = msg_send![cls, alloc];
                    msg_send![alloc, initWithLocale: locale]
                } else {
                    let alloc: *mut AnyObject = msg_send![cls, alloc];
                    msg_send![alloc, init]
                };

            let (locale_str, available) = if !recognizer.is_null() {
                let loc: *mut AnyObject = msg_send![recognizer, locale];
                let loc_id: *mut AnyObject = if !loc.is_null() {
                    msg_send![loc, localeIdentifier]
                } else {
                    std::ptr::null_mut()
                };
                let avail: Bool = msg_send![recognizer, isAvailable];
                (from_nsstring(loc_id), Some(avail.as_bool()))
            } else {
                (None, Some(false))
            };

            let ready =
                status == AppleSpeechAuthorizationStatus::Authorized && available == Some(true);
            let issue_message = if ready {
                None
            } else if status == AppleSpeechAuthorizationStatus::Denied {
                Some("Speech Recognition permission is denied in System Settings".into())
            } else if status == AppleSpeechAuthorizationStatus::NotDetermined {
                Some("Speech Recognition permission has not been granted yet".into())
            } else if available != Some(true) {
                Some("Apple Speech recognizer is not currently available for this locale".into())
            } else {
                Some("Apple Speech is not ready".into())
            };

            AppleSpeechAvailability {
                platform_supported: true,
                authorization_status: status,
                locale: locale_str,
                recognizer_available: available,
                ready,
                issue_message,
            }
        })
    }

    pub fn transcribe_wav(wav_bytes: &[u8], language: Option<&str>) -> Result<String, AppError> {
        let tmp_path =
            std::env::temp_dir().join(format!("yap_speech_{}.wav", uuid::Uuid::new_v4()));
        std::fs::write(&tmp_path, wav_bytes)
            .map_err(|e| AppError::Stt(format!("Failed to write temp WAV: {e}")))?;

        let res = transcribe_file(&tmp_path, language);
        let _ = std::fs::remove_file(&tmp_path);
        res
    }

    fn transcribe_file(path: &std::path::Path, language: Option<&str>) -> Result<String, AppError> {
        // SAFETY: All ObjC messaging stays within the autorelease pool closure.
        objc2::rc::autoreleasepool(|_| unsafe {
            let Some(cls) = AnyClass::get(c"SFSpeechRecognizer") else {
                return Err(AppError::Stt("SFSpeechRecognizer unavailable".into()));
            };
            let recognizer: *mut AnyObject =
                if let Some(locale_id) = apple_locale_for_language(language) {
                    let Some(locale_cls) = AnyClass::get(c"NSLocale") else {
                        return Err(AppError::Stt("NSLocale unavailable".into()));
                    };
                    let ns_id = nsstring(&locale_id);
                    if ns_id.is_null() {
                        return Err(AppError::Stt("Failed to create locale NSString".into()));
                    }
                    let locale: *mut AnyObject =
                        msg_send![locale_cls, localeWithLocaleIdentifier: ns_id];
                    let alloc: *mut AnyObject = msg_send![cls, alloc];
                    msg_send![alloc, initWithLocale: locale]
                } else {
                    let alloc: *mut AnyObject = msg_send![cls, alloc];
                    msg_send![alloc, init]
                };
            if recognizer.is_null() {
                return Err(AppError::Stt(
                    "Failed to initialize SFSpeechRecognizer".into(),
                ));
            }

            let Some(url_cls) = AnyClass::get(c"NSURL") else {
                return Err(AppError::Stt("NSURL unavailable".into()));
            };
            let path_ns = nsstring(&path.to_string_lossy());
            if path_ns.is_null() {
                return Err(AppError::Stt("Failed to create path NSString".into()));
            }
            let file_url: *mut AnyObject = msg_send![url_cls, fileURLWithPath: path_ns];

            let req_cls = AnyClass::get(c"SFSpeechURLRecognitionRequest")
                .ok_or_else(|| AppError::Stt("SFSpeechURLRecognitionRequest unavailable".into()))?;
            let req_alloc: *mut AnyObject = msg_send![req_cls, alloc];
            let request: *mut AnyObject = msg_send![req_alloc, initWithURL: file_url];
            if request.is_null() {
                return Err(AppError::Stt(
                    "Failed to create SFSpeechURLRecognitionRequest".into(),
                ));
            }

            let (tx, rx) = mpsc::channel::<Result<String, String>>();
            let block = RcBlock::new(move |result: *mut AnyObject, error: *mut AnyObject| {
                if !error.is_null() {
                    let desc: *mut AnyObject = msg_send![error, localizedDescription];
                    let msg = from_nsstring(desc).unwrap_or_else(|| "Apple Speech error".into());
                    let _ = tx.send(Err(msg));
                    return;
                }
                if !result.is_null() {
                    let is_final: Bool = msg_send![result, isFinal];
                    if is_final.as_bool() {
                        let best: *mut AnyObject = msg_send![result, bestTranscription];
                        let formatted: *mut AnyObject = msg_send![best, formattedString];
                        let text = from_nsstring(formatted).unwrap_or_default();
                        let _ = tx.send(Ok(text));
                    }
                }
            });

            let _task: *mut AnyObject =
                msg_send![recognizer, recognitionTaskWithRequest: request, resultHandler: &*block];

            match rx.recv_timeout(Duration::from_secs(60)) {
                Ok(Ok(text)) => Ok(text.trim().to_string()),
                Ok(Err(msg)) => Err(AppError::Stt(msg)),
                Err(_) => Err(AppError::Stt("Apple Speech timed out".into())),
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::apple_locale_for_language;

    #[test]
    fn maps_iso_languages_to_apple_speech_locales() {
        assert_eq!(apple_locale_for_language(None), None);
        assert_eq!(apple_locale_for_language(Some("auto")), None);
        assert_eq!(apple_locale_for_language(Some("multi")), None);
        assert_eq!(
            apple_locale_for_language(Some("ko")).as_deref(),
            Some("ko-KR")
        );
        assert_eq!(
            apple_locale_for_language(Some("en")).as_deref(),
            Some("en-US")
        );
        assert_eq!(
            apple_locale_for_language(Some("ja")).as_deref(),
            Some("ja-JP")
        );
        assert_eq!(
            apple_locale_for_language(Some("zh")).as_deref(),
            Some("zh-CN")
        );
        assert_eq!(
            apple_locale_for_language(Some("zh-Hans")).as_deref(),
            Some("zh-CN")
        );
        assert_eq!(
            apple_locale_for_language(Some("zh-TW")).as_deref(),
            Some("zh-TW")
        );
        assert_eq!(
            apple_locale_for_language(Some("en_GB")).as_deref(),
            Some("en-GB")
        );
    }
}
