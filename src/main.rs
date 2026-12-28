#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ledger;
mod store;
mod ui;

use gpui::{AppContext, Application, TitlebarOptions, WindowBounds, WindowOptions, px, size};
use gpui_component::{Root, TitleBar};
use std::{env, path::PathBuf, rc::Rc};

fn main() {
    let initial: Vec<PathBuf> = env::args_os().skip(1).map(PathBuf::from).collect();
    let platform =
        gpui_platform_windows::WindowsPlatform::new(false).expect("cannot start the window system");
    Application::with_platform(Rc::new(platform))
        .with_assets(gpui_kit_assets::Assets)
        .run(move |cx| {
            gpui_component::init(cx);
            ui::init(cx);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::centered(
                    None,
                    size(px(1440.), px(920.)),
                    cx,
                )),
                window_min_size: Some(size(px(980.), px(640.))),
                titlebar: Some(TitlebarOptions {
                    title: Some("Arvix".into()),
                    appears_transparent: true,
                    traffic_light_position: None,
                }),
                app_id: Some("Arvix".into()),
                ..TitleBar::window_options()
            };
            cx.open_window(options, move |window, cx| {
                let view = cx.new(|cx| ui::Arvix::new(initial, window, cx));
                cx.new(|cx| Root::new(view, window, cx))
            })
            .detach();
            cx.activate(true);
        });
}
