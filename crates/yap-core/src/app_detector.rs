use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default,
)]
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledApp {
    pub bundle_id: String,
    pub display_name: String,
}

/// List desktop apps the user can map (macOS Applications folders + running apps).
pub fn list_installed_apps() -> Vec<InstalledApp> {
    #[cfg(target_os = "macos")]
    {
        list_installed_apps_macos()
    }
    #[cfg(not(target_os = "macos"))]
    {
        Vec::new()
    }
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

    // SAFETY: ObjC messaging is confined to this autorelease pool; null checks guard each id.
    objc2::rc::autoreleasepool(|_| unsafe {
        let Some(ws_cls) = AnyClass::get(c"NSWorkspace") else {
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
fn list_installed_apps_macos() -> Vec<InstalledApp> {
    use std::collections::BTreeMap;
    use std::path::PathBuf;

    let mut by_id: BTreeMap<String, InstalledApp> = BTreeMap::new();

    for app in running_regular_apps() {
        if !app.bundle_id.is_empty() {
            by_id.insert(app.bundle_id.clone(), app);
        }
    }

    let mut roots = vec![
        PathBuf::from("/Applications"),
        PathBuf::from("/System/Applications"),
    ];
    if let Some(home) = std::env::var_os("HOME") {
        roots.push(PathBuf::from(home).join("Applications"));
    }

    for root in roots {
        collect_apps_in_dir(&root, &mut by_id, 0);
    }

    let mut apps: Vec<InstalledApp> = by_id.into_values().collect();
    apps.sort_by(|a, b| {
        a.display_name
            .to_ascii_lowercase()
            .cmp(&b.display_name.to_ascii_lowercase())
    });
    apps
}

#[cfg(target_os = "macos")]
fn collect_apps_in_dir(
    dir: &std::path::Path,
    out: &mut std::collections::BTreeMap<String, InstalledApp>,
    depth: usize,
) {
    if depth > 2 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let is_app = path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("app"));
        if is_app {
            if let Some(app) = app_from_bundle_path(&path) {
                out.entry(app.bundle_id.clone()).or_insert(app);
            }
            continue;
        }
        if path.is_dir() {
            collect_apps_in_dir(&path, out, depth + 1);
        }
    }
}

#[cfg(target_os = "macos")]
fn app_from_bundle_path(path: &std::path::Path) -> Option<InstalledApp> {
    use objc2::msg_send;
    use objc2::runtime::{AnyClass, AnyObject};
    use std::ffi::CString;

    let path_str = path.to_str()?;
    // SAFETY: ObjC messaging is confined to this autorelease pool; `?` exits on missing classes.
    objc2::rc::autoreleasepool(|_| unsafe {
        let bundle_cls = AnyClass::get(c"NSBundle")?;
        let ns_cls = AnyClass::get(c"NSString")?;
        let c_path = CString::new(path_str).ok()?;
        let path_ns: *mut AnyObject = msg_send![ns_cls, stringWithUTF8String: c_path.as_ptr()];
        let bundle: *mut AnyObject = msg_send![bundle_cls, bundleWithPath: path_ns];
        if bundle.is_null() {
            return None;
        }
        let bid_ns: *mut AnyObject = msg_send![bundle, bundleIdentifier];
        let bundle_id = nsstring_to_string(bid_ns);
        if bundle_id.is_empty() {
            return None;
        }

        let info: *mut AnyObject = msg_send![bundle, infoDictionary];
        let mut display_name = String::new();
        if !info.is_null() {
            for key in ["CFBundleDisplayName", "CFBundleName"] {
                let Ok(c_key) = CString::new(key) else {
                    continue;
                };
                let key_ns: *mut AnyObject =
                    msg_send![ns_cls, stringWithUTF8String: c_key.as_ptr()];
                let value_ns: *mut AnyObject = msg_send![info, objectForKey: key_ns];
                display_name = nsstring_to_string(value_ns);
                if !display_name.is_empty() {
                    break;
                }
            }
        }
        if display_name.is_empty() {
            display_name = path
                .file_stem()
                .map_or_else(|| bundle_id.clone(), |s| s.to_string_lossy().into_owned());
        }

        Some(InstalledApp {
            bundle_id,
            display_name,
        })
    })
}

#[cfg(target_os = "macos")]
fn running_regular_apps() -> Vec<InstalledApp> {
    use objc2::msg_send;
    use objc2::runtime::{AnyClass, AnyObject};

    // SAFETY: ObjC messaging is confined to this autorelease pool; null checks guard each id.
    objc2::rc::autoreleasepool(|_| unsafe {
        let Some(ws_cls) = AnyClass::get(c"NSWorkspace") else {
            return Vec::new();
        };
        let ws: *mut AnyObject = msg_send![ws_cls, sharedWorkspace];
        if ws.is_null() {
            return Vec::new();
        }
        let apps: *mut AnyObject = msg_send![ws, runningApplications];
        if apps.is_null() {
            return Vec::new();
        }
        let count: usize = msg_send![apps, count];
        let mut out = Vec::with_capacity(count);
        for i in 0..count {
            let app: *mut AnyObject = msg_send![apps, objectAtIndex: i];
            if app.is_null() {
                continue;
            }
            // NSApplicationActivationPolicyRegular == 0
            let policy: isize = msg_send![app, activationPolicy];
            if policy != 0 {
                continue;
            }
            let bundle_ns: *mut AnyObject = msg_send![app, bundleIdentifier];
            let name_ns: *mut AnyObject = msg_send![app, localizedName];
            let bundle_id = nsstring_to_string(bundle_ns);
            if bundle_id.is_empty() {
                continue;
            }
            let display_name = nsstring_to_string(name_ns);
            out.push(InstalledApp {
                bundle_id,
                display_name: if display_name.is_empty() {
                    String::new()
                } else {
                    display_name
                },
            });
        }
        for app in &mut out {
            if app.display_name.is_empty() {
                app.display_name = app.bundle_id.clone();
            }
        }
        out
    })
}

/// # Safety
///
/// `ns` must be a valid `NSString*` or null, and the caller must be inside an autorelease pool.
#[cfg(target_os = "macos")]
unsafe fn nsstring_to_string(ns: *mut objc2::runtime::AnyObject) -> String {
    if ns.is_null() {
        return String::new();
    }
    // SAFETY: `ns` is a non-null NSString; UTF8String is valid for the pool lifetime.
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
