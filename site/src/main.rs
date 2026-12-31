//! The views of viewr-ops, to try in a browser: each with its options, and the code that draws it like that.
//!
//! `cargo run` shows the same in a window.

#![forbid(unsafe_code)]

mod app;
mod code;
mod demos;
mod intro;
mod samples;

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    let viewport = eframe::egui::ViewportBuilder::default().with_inner_size([1280.0, 860.0]).with_min_inner_size([360.0, 400.0]);
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native("viewr-ops", options, Box::new(|cc| Ok(Box::new(app::Site::new(&cc.egui_ctx)))))
}

#[cfg(target_arch = "wasm32")]
fn main() {
    use eframe::wasm_bindgen::JsCast as _;

    wasm_bindgen_futures::spawn_local(async {
        let Some(document) = web_sys::window().and_then(|w| w.document()) else { return };
        let element = |id| document.get_element_by_id(id);
        let Some(canvas) = element("canvas").and_then(|c| c.dyn_into::<web_sys::HtmlCanvasElement>().ok()) else { return };
        _ = canvas.remove_attribute("hidden");
        let site = Box::new(|cc: &eframe::CreationContext<'_>| Ok(Box::new(app::Site::new(&cc.egui_ctx)) as Box<dyn eframe::App>));
        match eframe::WebRunner::new().start(canvas.clone(), eframe::WebOptions::default(), site).await {
            // The text of the page has been replaced by what is drawn.
            Ok(()) => _ = element("about").map(|about| about.remove()),
            Err(_) => {
                canvas.remove();
                if let Some(state) = element("state") {
                    state.set_text_content(Some("The views are drawn with WebGL, which is switched off or missing in this browser."));
                }
            }
        }
    });
}
