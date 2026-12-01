use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PipelineState {
    #[default]
    Idle,
    Preparing,
    Recording,
    Transcribing,
    Polishing,
    Outputting,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum VoiceMode {
    #[default]
    Dictation,
    Ask,
    Translate,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CapsuleAlert {
    pub message: String,
    pub is_error: bool,
}

#[derive(Debug, Clone)]
pub enum CoreEvent {
    PipelineStateChanged {
        state: PipelineState,
        mode: VoiceMode,
    },
    AudioLevel {
        rms: f32,
        level: f32,
    },
    PartialTranscript {
        text: String,
    },
    TranscriptCompleted {
        history_id: i64,
        raw_text: String,
        polished_text: String,
        mode: VoiceMode,
    },
    AskStarted {
        question: String,
    },
    AskChunk {
        chunk: String,
    },
    AskCompleted {
        history_id: i64,
        question: String,
        answer: String,
    },
    CapsuleAlert(CapsuleAlert),
    HistoryUpdated,
    ConfigUpdated,
    HotkeyError(Option<String>),
}
