//! Core voice-to-text, local & BYOK STT/LLM engine for Yap.

pub mod app_detector;
pub mod audio;
pub mod config;
pub mod credentials;
pub mod dictionary_io;
pub mod engine;
pub mod error;
pub mod events;
pub mod hotkey;
pub mod language_variants;
pub mod llm;
pub mod output;
pub mod permissions;
pub mod personalization;
pub mod pipeline;
pub mod selection;
pub mod storage;
pub mod stt;
pub mod voice_intent;
