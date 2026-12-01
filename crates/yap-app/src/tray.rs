use async_channel::Sender;
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    ShowMainWindow,
    ToggleDictation,
    PasteLast,
    Quit,
}

pub struct TrayHandle {
    _tray: TrayIcon,
}

pub fn init_tray(tx: Sender<TrayAction>) -> anyhow::Result<TrayHandle> {
    let menu = Menu::new();
    let show_item = MenuItem::with_id("show", "Show Yap", true, None);
    let dictate_item = MenuItem::with_id("dictate", "Start / Stop Dictation", true, None);
    let paste_item = MenuItem::with_id("paste_last", "Paste Last Transcript", true, None);
    let quit_item = MenuItem::with_id("quit", "Quit Yap", true, None);

    menu.append(&show_item)?;
    menu.append(&dictate_item)?;
    menu.append(&paste_item)?;
    menu.append(&PredefinedMenuItem::separator())?;
    menu.append(&quit_item)?;

    MenuEvent::set_event_handler(Some(move |ev: MenuEvent| {
        let action = match ev.id().0.as_str() {
            "show" => Some(TrayAction::ShowMainWindow),
            "dictate" => Some(TrayAction::ToggleDictation),
            "paste_last" => Some(TrayAction::PasteLast),
            "quit" => Some(TrayAction::Quit),
            _ => None,
        };
        if let Some(act) = action {
            let _ = tx.send_blocking(act);
        }
    }));

    let icon = build_template_mic_icon()?;
    let tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_icon(icon)
        .with_icon_as_template(true)
        .with_tooltip("Yap — Local Voice Input")
        .build()?;

    Ok(TrayHandle { _tray: tray })
}

fn build_template_mic_icon() -> anyhow::Result<Icon> {
    // 22x22 RGBA monochrome template: boom mic hanging from above
    const W: usize = 22;
    const H: usize = 22;
    let mut rgba = vec![0u8; W * H * 4];

    let mut set_px = |x: usize, y: usize, a: u8| {
        if x < W && y < H {
            let idx = (y * W + x) * 4;
            rgba[idx] = 0;
            rgba[idx + 1] = 0;
            rgba[idx + 2] = 0;
            rgba[idx + 3] = a;
        }
    };

    // Boom mount
    for x in 7..=14 {
        set_px(x, 2, 255);
    }
    // Boom arm
    for y in 3..=5 {
        set_px(10, y, 255);
        set_px(11, y, 255);
    }
    // Cradle (inverted U above capsule)
    for x in 7..=14 {
        set_px(x, 6, 220);
    }
    for y in 7..=11 {
        set_px(6, y, 220);
        set_px(15, y, 220);
    }
    // Mic capsule hanging below (x: 8..=13, y: 9..=18)
    for y in 9..=18 {
        for x in 8..=13 {
            let corner = (y == 9 || y == 18) && (x == 8 || x == 13);
            if !corner {
                set_px(x, y, 255);
            }
        }
    }

    Ok(Icon::from_rgba(rgba, W as u32, H as u32)?)
}
