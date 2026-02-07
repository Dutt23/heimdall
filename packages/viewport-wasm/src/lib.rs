use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn viewport_query() -> String {
    "viewport_wasm initialized".to_string()
}
