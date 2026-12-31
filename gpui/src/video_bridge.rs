use ::jni::{
    jni_sig, jni_str,
    objects::{JString, JValue},
};
use gpui_mobile::android::jni;
use std::sync::Mutex;

pub type Event = (usize, usize, String);
static EVENTS: Mutex<Option<async_channel::Sender<Event>>> = Mutex::new(None);
pub fn connect() -> async_channel::Receiver<Event> {
    let (tx, rx) = async_channel::unbounded();
    *EVENTS.lock().unwrap() = Some(tx);
    rx
}

#[no_mangle]
pub extern "system" fn Java_io_github_lanpropro_ddmonitor_gpui_TabletActivity_signal(
    _env: *mut ::jni::sys::JNIEnv,
    _class: ::jni::sys::jclass,
    id: i64,
    generation: i32,
    event: JString<'_>,
) {
    if let Ok(guard) = EVENTS.lock() {
        if let Some(tx) = guard.as_ref() {
            let _ = tx.try_send((id as usize, generation as usize, event.to_string()));
        }
    }
}

pub fn apply(snapshot: &str) -> Result<(), String> {
    send(snapshot, false)
}

pub fn command(value: &str) {
    if let Err(e) = send(value, true) {
        log::warn!("Tablet controls: {e}");
    }
}

pub fn brightness(value: f32) {
    if value.is_finite() {
        command(&format!("brightness:{value}"))
    }
}

fn send(snapshot: &str, controls: bool) -> Result<(), String> {
    jni::with_env(|env| {
        let activity = jni::activity(env)?;
        let data = env.new_string(snapshot).map_err(|e| e.to_string())?;
        let result = env.call_method(
            &activity,
            if controls {
                jni_str!("tabletCommand")
            } else {
                jni_str!("updateWall")
            },
            jni_sig!("(Ljava/lang/String;)V"),
            &[JValue::Object(&data)],
        );
        if result.is_err() {
            env.exception_clear();
        }
        result.map(|_| ()).map_err(|e| e.to_string())
    })
}
