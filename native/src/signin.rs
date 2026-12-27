//! `vexclient-launcher --signin <url>`: a small window showing Microsoft's sign-in page. It's a separate
//! process that only runs while signing in, so the launcher itself never runs a web view.
//! When Microsoft sends the browser back to the desktop redirect, it prints `REDIRECT <url>` and exits.

use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::{Icon, WindowBuilder};
use wry::{WebContext, WebViewBuilder};

enum UserEv {
    Done,
}

pub fn run(url: &str) -> i32 {
    if !url.starts_with("https://login.") {
        return 2;
    }
    let event_loop = EventLoopBuilder::<UserEv>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    let icon = crate::images::asset("../icons/icon.png").and_then(|b| image::load_from_memory(b).ok()).map(|i| i.to_rgba8()).and_then(|i| Icon::from_rgba(i.as_raw().clone(), i.width(), i.height()).ok());
    let window = match WindowBuilder::new().with_title("Sign in with Microsoft").with_inner_size(tao::dpi::LogicalSize::new(500.0, 680.0)).with_window_icon(icon).build(&event_loop) {
        Ok(w) => w,
        Err(_) => return 1,
    };
    let mut web_ctx = WebContext::new(Some(crate::config::dir("webview")));
    let builder = WebViewBuilder::new_with_web_context(&mut web_ctx).with_url(url).with_navigation_handler(move |u| {
        if u.starts_with(crate::auth::NATIVE_REDIRECT) {
            println!("REDIRECT {u}");
            use std::io::Write;
            let _ = std::io::stdout().flush();
            let _ = proxy.send_event(UserEv::Done);
            return false;
        }
        true
    });
    let webview = match builder.build(&window) {
        Ok(w) => w,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    event_loop.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        let _keep = &webview;
        match event {
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } | Event::UserEvent(UserEv::Done) => *flow = ControlFlow::Exit,
            _ => {}
        }
    });
}
