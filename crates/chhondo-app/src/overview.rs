use chhondo_core::Service;
use gpui::{div, prelude::*, Context, Window};
use std::sync::Arc;

pub struct OverviewView;

impl OverviewView {
    pub fn new(_s: Arc<Service>, _w: &mut Window, _cx: &mut Context<Self>) -> Self {
        Self
    }
}

impl gpui::Render for OverviewView {
    fn render(&mut self, _w: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child("overview")
    }
}
