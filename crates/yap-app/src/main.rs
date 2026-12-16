mod assets;
mod state;
mod tray;
mod views;

use crate::assets::YapAssets;
use crate::state::{apply_theme, AppState, AppStateHandle};
use crate::tray::{init_tray, tray_menu_model, TrayAction};
use crate::views::ask_panel::AskPanelView;
use crate::views::capsule::CapsuleView;
use crate::views::main_window::MainWindowView;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use tracing_subscriber::EnvFilter;
use yap_core::config::HotkeyConfig;
use yap_core::engine::YapEngine;
use yap_core::events::{CoreEvent, PipelineState, VoiceMode};
use yap_core::hotkey::global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use yap_core::hotkey::{parse_global_hotkey, HotkeyEvent, HotkeyRole, HotkeyTriggerState};

type RegisteredHotkeys = Rc<
    RefCell<
        Vec<(
            u32,
            HotkeyRole,
            yap_core::hotkey::global_hotkey::hotkey::HotKey,
        )>,
    >,
>;

actions!(yap, [Quit, CancelActive]);

fn main() {
    if std::env::args().any(|a| a == "--version" || a == "-V") {
        println!("yap {}", env!("YAP_GIT_VERSION"));
        return;
    }

    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env().add_directive(tracing::Level::INFO.into()))
        .init();

    let engine = match YapEngine::initialize() {
        Ok(engine) => engine,
        Err(err) => {
            eprintln!("Failed to initialize YapEngine: {err:#}");
            std::process::exit(1);
        }
    };

    // Shared with Application::on_reopen so Dock icon clicks can restore the
    // main window after the traffic-light close button hides it (tray stays alive).
    let main_handle: Rc<RefCell<Option<AnyWindowHandle>>> = Rc::new(RefCell::new(None));
    let state_for_reopen: Rc<RefCell<Option<Entity<AppState>>>> = Rc::new(RefCell::new(None));

    let app = gpui_kit::application().with_assets(YapAssets);
    {
        let main_reopen = Rc::clone(&main_handle);
        let state_reopen = Rc::clone(&state_for_reopen);
        app.on_reopen(move |cx| {
            let Some(state) = state_reopen.borrow().clone() else {
                return;
            };
            ensure_main_window(&main_reopen, &state, cx);
        });
    }
    app.run(move |cx| {
        gpui_kit::init(cx);

        let cfg = engine.get_config();
        apply_theme(cfg.theme, None, cx);

        let state_entity = cx.new(|_| AppState::new(Arc::clone(&engine)));
        cx.set_global(AppStateHandle(state_entity.clone()));
        *state_for_reopen.borrow_mut() = Some(state_entity.clone());

        // Tray icon (kept alive for app lifetime)
        let (tray_tx, tray_rx) = async_channel::unbounded::<TrayAction>();
        let tray_guard = {
            let st = state_entity.read(cx);
            let model = tray_menu_model(&st.config.personalization, &st.i18n);
            init_tray(tray_tx, &model).ok().map(Rc::new)
        };

        // Main-thread GlobalHotKeyManager for standard combos
        let hotkey_mgr = GlobalHotKeyManager::new().ok().map(Rc::new);
        let registered_hotkeys: RegisteredHotkeys = Rc::new(RefCell::new(Vec::new()));
        sync_global_hotkeys(&hotkey_mgr, &registered_hotkeys, &cfg.hotkeys);

        let (ghk_tx, ghk_rx) = async_channel::unbounded::<u32>();
        let (ghk_rel_tx, ghk_rel_rx) = async_channel::unbounded::<u32>();
        GlobalHotKeyEvent::set_event_handler(Some(move |ev: GlobalHotKeyEvent| match ev.state {
            HotKeyState::Pressed => {
                let _ = ghk_tx.send_blocking(ev.id);
            }
            HotKeyState::Released => {
                let _ = ghk_rel_tx.send_blocking(ev.id);
            }
        }));

        // Open Main Window
        let capsule_handle: Rc<RefCell<Option<AnyWindowHandle>>> = Rc::new(RefCell::new(None));
        let ask_handle: Rc<RefCell<Option<AnyWindowHandle>>> = Rc::new(RefCell::new(None));

        ensure_main_window(&main_handle, &state_entity, cx);

        // Keyboard shortcut actions
        cx.on_action(|_: &Quit, cx| cx.quit());
        cx.bind_keys([KeyBinding::new("cmd-q", Quit, None)]);

        // Global hotkey event bridge
        let eng_hk = Arc::clone(&engine);
        let reg_p = Rc::clone(&registered_hotkeys);
        cx.spawn(async move |_cx| {
            while let Ok(id) = ghk_rx.recv().await {
                if let Some(role) = reg_p
                    .borrow()
                    .iter()
                    .find(|(i, _, _)| *i == id)
                    .map(|(_, r, _)| *r)
                {
                    eng_hk.handle_hotkey_event(HotkeyEvent {
                        role,
                        state: HotkeyTriggerState::Pressed,
                    });
                }
            }
        })
        .detach();

        let eng_hk_rel = Arc::clone(&engine);
        let reg_r = Rc::clone(&registered_hotkeys);
        cx.spawn(async move |_cx| {
            while let Ok(id) = ghk_rel_rx.recv().await {
                if let Some(role) = reg_r
                    .borrow()
                    .iter()
                    .find(|(i, _, _)| *i == id)
                    .map(|(_, r, _)| *r)
                {
                    eng_hk_rel.handle_hotkey_event(HotkeyEvent {
                        role,
                        state: HotkeyTriggerState::Released,
                    });
                }
            }
        })
        .detach();

        // Tray action loop
        let eng_tray = Arc::clone(&engine);
        let st_tray = state_entity.clone();
        let main_tray = Rc::clone(&main_handle);
        let tray_act = tray_guard.clone();
        cx.spawn(async move |cx| {
            while let Ok(act) = tray_rx.recv().await {
                match act {
                    TrayAction::ShowMainWindow => {
                        cx.update(|cx| ensure_main_window(&main_tray, &st_tray, cx));
                    }
                    TrayAction::ToggleDictation => {
                        eng_tray.toggle_recording(VoiceMode::Dictation);
                    }
                    TrayAction::PasteLast => {
                        let _ = eng_tray.paste_last_transcript();
                    }
                    TrayAction::SelectScene(scene_id) => {
                        cx.update(|cx| {
                            let changed = st_tray.update(cx, |st, cx| {
                                if st.config.personalization.active_scene_id == scene_id {
                                    return false;
                                }
                                st.config.personalization.active_scene_id = scene_id;
                                st.save_config(cx, None);
                                cx.notify();
                                true
                            });
                            // Re-clicking the active CheckMenuItem toggles it off in muda;
                            // rebuild so the radio-like checkmark stays on.
                            if !changed {
                                if let Some(tray) = tray_act.as_ref() {
                                    let model = {
                                        let st = st_tray.read(cx);
                                        tray_menu_model(&st.config.personalization, &st.i18n)
                                    };
                                    tray.refresh_menu(&model);
                                }
                            }
                        });
                    }
                    TrayAction::Quit => {
                        cx.update(|cx| cx.quit());
                    }
                }
            }
        })
        .detach();

        // CoreEvent -> GPUI State + Floating Windows loop
        let rx = engine.events_rx.clone();
        let st_ev = state_entity.clone();
        let cap_ev = Rc::clone(&capsule_handle);
        let ask_ev = Rc::clone(&ask_handle);
        let hk_mgr_ev = hotkey_mgr;
        let reg_ev = Rc::clone(&registered_hotkeys);
        let eng_ev = Arc::clone(&engine);
        let tray_ev = tray_guard.clone();

        cx.spawn(async move |cx| {
            let _keep_tray = tray_guard;
            while let Ok(event) = rx.recv().await {
                cx.update(|cx| match event {
                    CoreEvent::PipelineStateChanged { state, mode } => {
                        let auto_hide = st_ev.read(cx).config.capsule_auto_hide;
                        st_ev.update(cx, |st, cx| {
                            st.pipeline_state = state;
                            st.voice_mode = mode;
                            if state == PipelineState::Recording {
                                st.recording_started_at = Some(std::time::Instant::now());
                                st.alert = None;
                            } else if state == PipelineState::Idle {
                                st.recording_started_at = None;
                                st.waveform_bars = [0.0; 16];
                            }
                            cx.notify();
                        });

                        if state != PipelineState::Idle {
                            ensure_capsule_window(&cap_ev, &st_ev, cx);
                        } else if auto_hide {
                            if st_ev.read(cx).alert.is_some() {
                                schedule_capsule_auto_hide(&cap_ev, &st_ev, cx);
                            } else if let Some(h) = cap_ev.borrow_mut().take() {
                                let _ = h.update(cx, |_, w, _| w.remove_window());
                            }
                        }
                    }
                    CoreEvent::AudioLevel { level, .. } => {
                        st_ev.update(cx, |st, cx| {
                            st.push_audio_level(level);
                            cx.notify();
                        });
                    }
                    CoreEvent::AskStarted { question } => {
                        st_ev.update(cx, |st, cx| {
                            st.ask_session.question = question;
                            st.ask_session.answer.clear();
                            st.ask_session.streaming = true;
                            st.ask_session.copied = false;
                            cx.notify();
                        });
                        let ask_alive = ask_ev.borrow().as_ref().is_some_and(|h| {
                            h.update(cx, |_, w, _| configure_floating_panel(w, false))
                                .is_ok()
                        });
                        if !ask_alive {
                            let ask_store = Rc::clone(&ask_ev);
                            let task = open_ask_window(&st_ev, cx);
                            cx.spawn(async move |_cx| {
                                match task.await {
                                    Ok((h, _)) => *ask_store.borrow_mut() = Some(h),
                                    Err(err) => {
                                        tracing::error!("failed to open ask window: {err:#}")
                                    }
                                }
                            })
                            .detach();
                        }
                    }
                    CoreEvent::AskChunk { chunk } => {
                        st_ev.update(cx, |st, cx| {
                            st.ask_session.answer.push_str(&chunk);
                            cx.notify();
                        });
                    }
                    CoreEvent::AskCompleted {
                        question, answer, ..
                    } => {
                        st_ev.update(cx, |st, cx| {
                            st.ask_session.question = question;
                            st.ask_session.answer = answer;
                            st.ask_session.streaming = false;
                            cx.notify();
                        });
                    }
                    CoreEvent::CapsuleAlert(alert) => {
                        let is_err = alert.is_error;
                        st_ev.update(cx, |st, cx| {
                            st.alert = Some(alert);
                            // Error / status alerts replace listening UI — drop leftover bars.
                            st.waveform_bars = [0.0; 16];
                            cx.notify();
                        });
                        if is_err {
                            ensure_capsule_window(&cap_ev, &st_ev, cx);
                            if st_ev.read(cx).config.capsule_auto_hide {
                                schedule_capsule_auto_hide(&cap_ev, &st_ev, cx);
                            }
                        }
                    }
                    CoreEvent::HistoryUpdated => {
                        st_ev.update(cx, |st, cx| {
                            st.refresh_data();
                            cx.notify();
                        });
                    }
                    CoreEvent::ConfigUpdated => {
                        let next = eng_ev.get_config();
                        sync_global_hotkeys(&hk_mgr_ev, &reg_ev, &next.hotkeys);
                        if let Some(tray) = tray_ev.as_ref() {
                            let model = {
                                let st = st_ev.read(cx);
                                tray_menu_model(&st.config.personalization, &st.i18n)
                            };
                            tray.refresh_menu(&model);
                        }
                    }
                    CoreEvent::HotkeyError(err) => {
                        st_ev.update(cx, |st, cx| {
                            st.hotkey_error = err;
                            cx.notify();
                        });
                    }
                    CoreEvent::PartialTranscript { .. } | CoreEvent::TranscriptCompleted { .. } => {
                    }
                });
            }
        })
        .detach();
    });
}

fn sync_global_hotkeys(
    mgr: &Option<Rc<GlobalHotKeyManager>>,
    registered: &RegisteredHotkeys,
    cfg: &HotkeyConfig,
) {
    let Some(mgr) = mgr else {
        return;
    };
    let mut reg = registered.borrow_mut();
    if !reg.is_empty() {
        let old: Vec<_> = reg.iter().map(|(_, _, hk)| *hk).collect();
        let _ = mgr.unregister_all(&old);
        reg.clear();
    }
    for (role, binding) in [
        (HotkeyRole::Dictation, &cfg.dictation),
        (HotkeyRole::Ask, &cfg.ask),
        (HotkeyRole::Translate, &cfg.translate),
    ] {
        if let Some(hk) = parse_global_hotkey(binding) {
            if mgr.register(hk).is_ok() {
                reg.push((hk.id(), role, hk));
            }
        }
    }
}

fn main_window_options(bounds: Bounds<Pixels>) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(840.), px(580.))),
        titlebar: Some(TitlebarOptions {
            title: Some("Yap".into()),
            appears_transparent: true,
            traffic_light_position: Some(point(px(14.), px(13.))),
        }),
        app_owns_titlebar_drag: true,
        ..Default::default()
    }
}

fn open_main_window(
    state: &Entity<AppState>,
    cx: &mut App,
) -> Task<anyhow::Result<(AnyWindowHandle, Entity<MainWindowView>)>> {
    let bounds = Bounds::centered(None, size(px(1040.), px(720.)), cx);
    let options = main_window_options(bounds);
    let st = state.clone();
    gpui_kit::open_window(options, cx, move |window, cx| {
        cx.new(|cx| MainWindowView::new(st, window, cx))
    })
}

/// Activate an existing main window, or open a new one if it was closed (e.g. traffic-light X).
fn ensure_main_window(
    main_handle: &Rc<RefCell<Option<AnyWindowHandle>>>,
    state: &Entity<AppState>,
    cx: &mut App,
) {
    let need_open = main_handle
        .borrow()
        .as_ref()
        .and_then(|h| h.update(cx, |_, w, _| w.activate_window()).ok())
        .is_none();
    if need_open {
        let handle = Rc::clone(main_handle);
        let task = open_main_window(state, cx);
        cx.spawn(async move |_cx| {
            match task.await {
                Ok((h, _)) => *handle.borrow_mut() = Some(h),
                Err(err) => tracing::error!("failed to open main window: {err:#}"),
            }
        })
        .detach();
    }
}

fn ensure_capsule_window(
    cap_handle: &Rc<RefCell<Option<AnyWindowHandle>>>,
    state: &Entity<AppState>,
    cx: &mut App,
) {
    let alive = cap_handle.borrow().as_ref().is_some_and(|h| {
        h.update(cx, |_, w, _| configure_floating_panel(w, true))
            .is_ok()
    });
    if !alive {
        let handle = Rc::clone(cap_handle);
        let task = open_capsule_window(state, cx);
        cx.spawn(async move |_cx| {
            match task.await {
                Ok((h, _)) => *handle.borrow_mut() = Some(h),
                Err(err) => tracing::error!("failed to open capsule window: {err:#}"),
            }
        })
        .detach();
    }
}

fn schedule_capsule_auto_hide(
    cap_handle: &Rc<RefCell<Option<AnyWindowHandle>>>,
    state: &Entity<AppState>,
    cx: &mut App,
) {
    let cap = Rc::clone(cap_handle);
    let st = state.clone();
    cx.spawn(async move |cx| {
        cx.background_executor()
            .timer(std::time::Duration::from_millis(2500))
            .await;
        cx.update(|cx| {
            let idle = st.read(cx).pipeline_state == PipelineState::Idle;
            let auto_hide = st.read(cx).config.capsule_auto_hide;
            if idle && auto_hide {
                if let Some(h) = cap.borrow_mut().take() {
                    let _ = h.update(cx, |_, w, _| w.remove_window());
                }
            }
        });
    })
    .detach();
}

#[cfg(target_os = "macos")]
fn configure_floating_panel(window: &mut Window, transparent_pill: bool) {
    use objc2::msg_send;
    use objc2::runtime::{AnyObject, Bool};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::AppKit(appkit) = handle.as_raw() else {
        return;
    };
    let ns_view = appkit.ns_view.as_ptr() as *mut AnyObject;
    if ns_view.is_null() {
        return;
    }
    unsafe {
        let ns_window: *mut AnyObject = msg_send![ns_view, window];
        if ns_window.is_null() {
            return;
        }
        let _: () = msg_send![ns_window, setHidesOnDeactivate: Bool::NO];
        let _: () = msg_send![ns_window, setMovableByWindowBackground: Bool::YES];
        if transparent_pill {
            let _: () = msg_send![ns_window, setHasShadow: Bool::NO];
        }
        let _: () = msg_send![ns_window, orderFrontRegardless];
    }
}

#[cfg(not(target_os = "macos"))]
fn configure_floating_panel(_window: &mut Window, _transparent_pill: bool) {}

fn open_capsule_window(
    state: &Entity<AppState>,
    cx: &mut App,
) -> Task<anyhow::Result<(AnyWindowHandle, Entity<CapsuleView>)>> {
    let win_w = px(350.);
    let win_h = px(60.);
    let bounds = if let Some(display) = cx.primary_display() {
        let db = display.bounds();
        let x = db.origin.x + (db.size.width - win_w) * 0.5;
        let y = db.origin.y + db.size.height - win_h - px(96.);
        Bounds::new(point(x, y), size(win_w, win_h))
    } else {
        Bounds::centered(None, size(win_w, win_h), cx)
    };
    let options = WindowOptions {
        kind: WindowKind::PopUp,
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: None,
        is_movable: true,
        is_resizable: false,
        is_minimizable: false,
        focus: false,
        show: true,
        window_background: WindowBackgroundAppearance::Transparent,
        ..Default::default()
    };
    let st = state.clone();
    let built = Rc::new(RefCell::new(None));
    let window = cx.open_window(options, {
        let built = Rc::clone(&built);
        move |window, cx| {
            window.set_rem_size(cx.theme().font_size);
            configure_floating_panel(window, true);
            let view = cx.new(|cx| CapsuleView::new(st, cx));
            *built.borrow_mut() = Some(view.clone());
            view
        }
    });
    cx.spawn(async move |_| {
        let window = window.await?;
        let view = built
            .borrow_mut()
            .take()
            .ok_or_else(|| anyhow::anyhow!("open_capsule_window build closure did not run"))?;
        Ok((window.into(), view))
    })
}

fn open_ask_window(
    state: &Entity<AppState>,
    cx: &mut App,
) -> Task<anyhow::Result<(AnyWindowHandle, Entity<AskPanelView>)>> {
    let bounds = Bounds::centered(None, size(px(520.), px(380.)), cx);
    let options = WindowOptions {
        kind: WindowKind::PopUp,
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: None,
        is_movable: true,
        is_resizable: false,
        is_minimizable: false,
        focus: true,
        show: true,
        ..Default::default()
    };
    let st = state.clone();
    gpui_kit::open_window(options, cx, move |window, cx| {
        configure_floating_panel(window, false);
        cx.new(|cx| AskPanelView::new(st, cx))
    })
}

#[cfg(test)]
mod tests {
    use super::main_window_options;
    use gpui_kit::{point, px, size, Bounds};

    #[test]
    fn main_window_uses_transparent_titlebar_and_app_drag() {
        let bounds = Bounds::new(point(px(0.), px(0.)), size(px(1040.), px(720.)));
        let opts = main_window_options(bounds);
        let tb = opts
            .titlebar
            .expect("main window should have titlebar options");
        assert!(tb.appears_transparent);
        assert!(tb.traffic_light_position.is_some());
        assert!(opts.app_owns_titlebar_drag);
    }
}
