use std::path::PathBuf;
use std::sync::mpsc::Sender;

use eframe::egui;
use wry::dpi::{LogicalPosition, LogicalSize};
use wry::{Rect, WebContext, WebView, WebViewBuilder};

use super::WebEvent;

const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/144.0.0.0 Safari/537.36";

pub struct EmbeddedWebView {
    // The webview must drop before its context.
    webview: Option<WebView>,
    context: Option<WebContext>,
    bounds: Option<Rect>,
    visible: bool,
    sender: Sender<WebEvent>,
}

impl EmbeddedWebView {
    pub fn new(sender: Sender<WebEvent>) -> Self {
        Self {
            webview: None,
            context: None,
            bounds: None,
            visible: false,
            sender,
        }
    }

    pub fn show(
        &mut self,
        frame: &eframe::Frame,
        ctx: &egui::Context,
        rect: egui::Rect,
        url: &str,
    ) -> Result<(), String> {
        let bounds = to_wry_rect(rect);

        if self.webview.is_none() {
            let directory = data_directory();
            std::fs::create_dir_all(&directory)
                .map_err(|error| format!("Could not create the webview profile: {error}"))?;

            let mut context = WebContext::new(Some(directory));
            let sender = self.sender.clone();
            let ctx = ctx.clone();
            let webview = WebViewBuilder::new_with_web_context(&mut context)
                .with_url(url)
                .with_bounds(bounds)
                .with_user_agent(USER_AGENT)
                .with_navigation_handler(move |url| {
                    let _ = sender.send(WebEvent::Url(url.clone()));
                    ctx.request_repaint();
                    true
                })
                .build_as_child(frame)
                .map_err(|error| format!("Could not create the embedded Deezer player: {error}"))?;

            self.context = Some(context);
            self.webview = Some(webview);
            self.bounds = Some(bounds);
            self.visible = true;
            return Ok(());
        }

        let webview = self.webview.as_ref().expect("checked above");
        webview
            .load_url(url)
            .map_err(|error| format!("Could not open the Deezer player page: {error}"))?;
        webview
            .set_bounds(bounds)
            .map_err(|error| format!("Could not position the Deezer player: {error}"))?;
        webview
            .set_visible(true)
            .map_err(|error| format!("Could not show the Deezer player: {error}"))?;
        self.bounds = Some(bounds);
        self.visible = true;
        Ok(())
    }

    pub fn set_bounds(&mut self, rect: egui::Rect) {
        let bounds = to_wry_rect(rect);
        if let Some(webview) = &self.webview {
            if self.bounds != Some(bounds) {
                let _ = webview.set_bounds(bounds);
                self.bounds = Some(bounds);
            }
        }
    }

    pub fn hide(&mut self) {
        if !self.visible {
            return;
        }
        if let Some(webview) = &self.webview {
            let _ = webview.set_visible(false);
        }
        self.visible = false;
    }
}

fn to_wry_rect(rect: egui::Rect) -> Rect {
    Rect {
        position: LogicalPosition::new(rect.left() as f64, rect.top() as f64).into(),
        size: LogicalSize::new(rect.width() as f64, rect.height() as f64).into(),
    }
}

fn data_directory() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("Deenozor")
        .join("webview2")
}
