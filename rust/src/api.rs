use flutter_rust_bridge::frb;

#[frb(sync)]
pub fn dispatch(request: String) -> String {
    crate::session::dispatch(&request)
}
