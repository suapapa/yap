use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ContextFamily {
    Email,
    WorkChat,
    PersonalChat,
    Document,
    ProjectManagement,
    DeveloperCollaboration,
    PromptOrCode,
    Support,
    Social,
    #[default]
    General,
}

impl ContextFamily {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Email => "email",
            Self::WorkChat => "work_chat",
            Self::PersonalChat => "personal_chat",
            Self::Document => "document",
            Self::ProjectManagement => "project_management",
            Self::DeveloperCollaboration => "developer_collaboration",
            Self::PromptOrCode => "prompt_or_code",
            Self::Support => "support",
            Self::Social => "social",
            Self::General => "general",
        }
    }

    pub fn from_db(s: &str) -> Self {
        match s {
            "email" => Self::Email,
            "work_chat" => Self::WorkChat,
            "personal_chat" => Self::PersonalChat,
            "document" => Self::Document,
            "project_management" => Self::ProjectManagement,
            "developer_collaboration" => Self::DeveloperCollaboration,
            "prompt_or_code" => Self::PromptOrCode,
            "support" => Self::Support,
            "social" => Self::Social,
            _ => Self::General,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Email => "Email",
            Self::WorkChat => "Work Chat",
            Self::PersonalChat => "Personal Chat",
            Self::Document => "Document",
            Self::ProjectManagement => "Project Management",
            Self::DeveloperCollaboration => "Developer Collab",
            Self::PromptOrCode => "Code & Prompts",
            Self::Support => "Support",
            Self::Social => "Social",
            Self::General => "General",
        }
    }

    pub const ALL: &'static [ContextFamily] = &[
        Self::Email,
        Self::WorkChat,
        Self::PersonalChat,
        Self::Document,
        Self::ProjectManagement,
        Self::DeveloperCollaboration,
        Self::PromptOrCode,
        Self::Support,
        Self::Social,
        Self::General,
    ];
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContextProfile {
    pub id: String,
    pub label: String,
    pub bundle_id: String,
    pub family: ContextFamily,
}

impl Default for ContextProfile {
    fn default() -> Self {
        Self {
            id: "general".to_string(),
            label: "General".to_string(),
            bundle_id: String::new(),
            family: ContextFamily::General,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppMapping {
    pub app_identifier: String,
    pub display_name: String,
    pub family: ContextFamily,
    pub custom_scene_id: Option<String>,
}

fn builtin_family_for_bundle(bundle_id: &str, app_name: &str) -> ContextFamily {
    let b = bundle_id.to_ascii_lowercase();
    let n = app_name.to_ascii_lowercase();

    if b.contains("mail")
        || b.contains("outlook")
        || b.contains("thunderbird")
        || n.contains("mail")
    {
        return ContextFamily::Email;
    }
    if b.contains("slack") || b.contains("teams") || b.contains("zoom") || b.contains("discord") {
        return ContextFamily::WorkChat;
    }
    if b.contains("mobilesms")
        || b.contains("kakaotalk")
        || b.contains("telegram")
        || b.contains("whatsapp")
        || b.contains("line")
    {
        return ContextFamily::PersonalChat;
    }
    if b.contains("cursor")
        || b.contains("vscode")
        || b.contains("xcode")
        || b.contains("zed")
        || b.contains("terminal")
        || b.contains("iterm")
        || b.contains("warp")
        || b.contains("ghostty")
        || b.contains("jetbrains")
    {
        return ContextFamily::PromptOrCode;
    }
    if b.contains("notion")
        || b.contains("obsidian")
        || b.contains("pages")
        || b.contains("word")
        || b.contains("bear")
        || b.contains("typora")
    {
        return ContextFamily::Document;
    }
    if b.contains("linear") || b.contains("jira") || b.contains("asana") {
        return ContextFamily::ProjectManagement;
    }
    ContextFamily::General
}

pub fn detect_frontmost_context(user_mappings: &[AppMapping]) -> ContextProfile {
    let (bundle_id, app_name) = frontmost_macos_app();
    if bundle_id.is_empty() && app_name.is_empty() {
        return ContextProfile::default();
    }

    let lookup: HashMap<String, &AppMapping> = user_mappings
        .iter()
        .map(|m| (m.app_identifier.to_ascii_lowercase(), m))
        .collect();

    if let Some(mapped) = lookup
        .get(&bundle_id.to_ascii_lowercase())
        .or_else(|| lookup.get(&app_name.to_ascii_lowercase()))
    {
        return ContextProfile {
            id: mapped.app_identifier.clone(),
            label: if mapped.display_name.is_empty() {
                app_name
            } else {
                mapped.display_name.clone()
            },
            bundle_id,
            family: mapped.family,
        };
    }

    let family = builtin_family_for_bundle(&bundle_id, &app_name);
    ContextProfile {
        id: if bundle_id.is_empty() {
            app_name.to_ascii_lowercase()
        } else {
            bundle_id.clone()
        },
        label: if app_name.is_empty() {
            bundle_id.clone()
        } else {
            app_name
        },
        bundle_id,
        family,
    }
}

#[cfg(target_os = "macos")]
fn frontmost_macos_app() -> (String, String) {
    use objc2::msg_send;
    use objc2::runtime::{AnyClass, AnyObject};

    objc2::rc::autoreleasepool(|_| unsafe {
        let Some(ws_cls) = AnyClass::get("NSWorkspace") else {
            return (String::new(), String::new());
        };
        let ws: *mut AnyObject = msg_send![ws_cls, sharedWorkspace];
        if ws.is_null() {
            return (String::new(), String::new());
        }
        let app: *mut AnyObject = msg_send![ws, frontmostApplication];
        if app.is_null() {
            return (String::new(), String::new());
        }
        let bundle_ns: *mut AnyObject = msg_send![app, bundleIdentifier];
        let name_ns: *mut AnyObject = msg_send![app, localizedName];
        let bundle = nsstring_to_string(bundle_ns);
        let name = nsstring_to_string(name_ns);
        (bundle, name)
    })
}

#[cfg(target_os = "macos")]
unsafe fn nsstring_to_string(ns: *mut objc2::runtime::AnyObject) -> String {
    if ns.is_null() {
        return String::new();
    }
    let ptr: *const std::os::raw::c_char = objc2::msg_send![ns, UTF8String];
    if ptr.is_null() {
        return String::new();
    }
    std::ffi::CStr::from_ptr(ptr).to_string_lossy().into_owned()
}

#[cfg(not(target_os = "macos"))]
fn frontmost_macos_app() -> (String, String) {
    (String::new(), String::new())
}
