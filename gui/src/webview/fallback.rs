use std::sync::mpsc::Sender;

use eframe::egui;

use super::WebEvent;

pub struct EmbeddedWebView;

impl EmbeddedWebView {
    pub fn new(_sender: Sender<WebEvent>) -> Self {
        Self
    }

    pub fn show(
        &mut self,
        _frame: &eframe::Frame,
        _ctx: &egui::Context,
        _rect: egui::Rect,
        _url: &str,
    ) -> Result<(), String> {
        Err("Embedded Deezer player requires the Windows build".to_string())
    }

    pub fn set_bounds(&mut self, _rect: egui::Rect) {}

    pub fn hide(&mut self) {}
}
