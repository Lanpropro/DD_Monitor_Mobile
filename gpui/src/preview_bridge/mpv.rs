//! Minimal libmpv client + software render API. Handles and render calls never
//! leave the decoder thread. GPUI receives owned, opaque BGRA frames.
use super::{bili::PLAYER_UA, live::Output};
use crate::audio::Channel;
use libloading::os::windows::{
    Library, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32,
};
use std::{
    ffi::{c_char, c_void, CStr, CString},
    path::PathBuf,
    ptr,
    sync::OnceLock,
};

type Handle = *mut c_void;
#[repr(C)]
struct Param(i32, Handle);
const END: Param = Param(0, ptr::null_mut());
type Result<T> = std::result::Result<T, &'static str>;

// The library stays loaded for the lifetime of the process. libmpv exports
// cdecl functions, with opaque pointers for both the client and renderer.
macro_rules! api {
    ($($name:ident: $signature:ty),+ $(,)?) => {
        struct Api { _dll: Library, $($name: $signature,)+ }
        impl Api {
            fn open() -> Option<Self> {
                let path = PathBuf::from(std::env::var_os("DDMONITOR_MPV_DLL")?);
                if !path.is_absolute() {return None}
                // SAFETY: explicit, trusted libmpv path from the local launcher;
                // function signatures follow libmpv's client.h and render.h.
                unsafe {
                    let dll=Library::load_with_flags(path,LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
                    Some(Self { $($name:*dll.get::<$signature>(stringify!($name).as_bytes()).ok()?,)+ _dll:dll })
                }
            }
        }
    }
}
api! {
    mpv_create: unsafe extern "C" fn() -> Handle,
    mpv_initialize: unsafe extern "C" fn(Handle) -> i32,
    mpv_terminate_destroy: unsafe extern "C" fn(Handle),
    mpv_set_option_string: unsafe extern "C" fn(Handle,*const c_char,*const c_char)->i32,
    mpv_set_property_string: unsafe extern "C" fn(Handle,*const c_char,*const c_char)->i32,
    mpv_get_property: unsafe extern "C" fn(Handle,*const c_char,i32,Handle)->i32,
    mpv_command: unsafe extern "C" fn(Handle,*const *const c_char)->i32,
    mpv_wait_event: unsafe extern "C" fn(Handle,f64)->*const i32,
    mpv_render_context_create: unsafe extern "C" fn(*mut Handle,Handle,*mut Param)->i32,
    mpv_render_context_update: unsafe extern "C" fn(Handle)->u64,
    mpv_render_context_render: unsafe extern "C" fn(Handle,*mut Param)->i32,
    mpv_render_context_free: unsafe extern "C" fn(Handle),
}

pub(super) struct Player {
    api: &'static Api,
    client: Handle,
    renderer: Handle,
}

impl Drop for Player {
    fn drop(&mut self) {
        // SAFETY: these are unique handles, released in reverse creation order.
        unsafe {
            if !self.renderer.is_null() {
                (self.api.mpv_render_context_free)(self.renderer);
            }
            (self.api.mpv_terminate_destroy)(self.client);
        }
    }
}

impl Player {
    pub fn open(url: &str) -> Result<Self> {
        static API: OnceLock<Option<Api>> = OnceLock::new();
        let api = API.get_or_init(Api::open).as_ref().ok_or("decoder")?;
        // SAFETY: each string/parameter array lives through its synchronous call.
        unsafe {
            let client = (api.mpv_create)();
            if client.is_null() {
                return Err("decoder");
            }
            let mut player = Self {
                api,
                client,
                renderer: ptr::null_mut(),
            };
            for (key, value) in [
                ("config", "no"),
                ("load-scripts", "no"),
                ("ytdl", "no"),
                ("terminal", "no"),
                ("audio-file-auto", "no"),
                ("sub-auto", "no"),
                ("vo", "libmpv"),
                ("hwdec", "auto-safe"),
                ("vd-lavc-threads", "2"),
                ("mute", "yes"),
                ("network-timeout", "8"),
                ("cache-pause-initial", "no"),
                ("demuxer-readahead-secs", "1"),
                ("referrer", "https://live.bilibili.com/"),
                ("user-agent", PLAYER_UA),
            ] {
                let (k, v) = (CString::new(key).unwrap(), CString::new(value).unwrap());
                if (api.mpv_set_option_string)(client, k.as_ptr(), v.as_ptr()) < 0 {
                    return Err("decoder");
                }
            }
            if (api.mpv_initialize)(client) < 0 {
                return Err("decoder");
            }
            let mut args = [Param(1, c"sw".as_ptr().cast_mut().cast()), END];
            if (api.mpv_render_context_create)(&mut player.renderer, client, args.as_mut_ptr()) < 0
            {
                return Err("decoder");
            }
            let url = CString::new(url).map_err(|_| "unavailable")?;
            let command = [c"loadfile".as_ptr(), url.as_ptr(), ptr::null()];
            if (api.mpv_command)(client, command.as_ptr()) < 0 {
                return Err("error");
            }
            Ok(player)
        }
    }

    fn set(&self, key: &CStr, value: &str) -> Result<()> {
        let v = CString::new(value).unwrap();
        // SAFETY: valid client and NUL-terminated property name and value.
        let result =
            unsafe { (self.api.mpv_set_property_string)(self.client, key.as_ptr(), v.as_ptr()) };
        if result < 0 {
            return Err("decoder");
        }
        Ok(())
    }

    pub fn controls(&self, old: Option<&Output>, o: &Output) -> Result<()> {
        if old.is_none_or(|v| v.paused() != o.paused()) {
            self.set(c"pause", if o.paused() { "yes" } else { "no" })?;
        }
        if old.is_some_and(|v| v.audio_only) != o.audio_only {
            self.set(c"vid", if o.audio_only { "no" } else { "auto" })?;
        }
        if old.is_none_or(|v| v.volume != o.volume) {
            self.set(c"volume", &o.volume.to_string())?;
        }
        if old.map_or(Channel::Stereo, |v| v.channel) != o.channel {
            self.set(
                c"af",
                match o.channel {
                    Channel::Stereo => "",
                    Channel::Left => "lavfi=[pan=stereo|c0=c0|c1=c0]",
                    Channel::Right => "lavfi=[pan=stereo|c0=c1|c1=c1]",
                },
            )?;
        }
        if old.is_none_or(|v| v.audible != o.audible) {
            self.set(c"mute", if o.audible { "no" } else { "yes" })?;
        }
        Ok(())
    }

    fn dimension(&self, key: &CStr) -> u32 {
        let mut value = 0i64;
        // SAFETY: MPV_FORMAT_INT64 writes one i64. An unavailable property leaves zero.
        unsafe {
            (self.api.mpv_get_property)(self.client, key.as_ptr(), 4, (&raw mut value).cast());
        }
        value.clamp(0, 16384) as u32
    }

    pub fn size(&self) -> (u32, u32) {
        (self.dimension(c"dwidth"), self.dimension(c"dheight"))
    }

    pub fn poll(&self, seconds: f64) -> Result<bool> {
        // SAFETY: the first field of mpv_event is event_id. Read it before
        // the next wait. No advanced_control, so polling update is sufficient.
        unsafe {
            let mut delay = seconds;
            loop {
                match *(self.api.mpv_wait_event)(self.client, delay) {
                    0 => break,
                    1 | 7 => return Err("error"), // shutdown or end-file
                    _ => delay = 0.,
                }
            }
            Ok((self.api.mpv_render_context_update)(self.renderer) & 1 != 0)
        }
    }

    pub fn skip(&self) {
        let mut skip = 1i32;
        let mut args = [Param(13, (&raw mut skip).cast()), END];
        // SAFETY: MPV_RENDER_PARAM_SKIP_RENDERING consumes a valid int.
        unsafe {
            (self.api.mpv_render_context_render)(self.renderer, args.as_mut_ptr());
        }
    }

    pub fn draw(&self, w: u32, h: u32) -> Result<image::RgbaImage> {
        let mut pixels = image::RgbaImage::new(w, h);
        let mut size = [w as i32, h as i32];
        let mut stride = w as usize * 4;
        let mut args = [
            Param(17, size.as_mut_ptr().cast()),           // SW_SIZE
            Param(18, c"bgr0".as_ptr().cast_mut().cast()), // SW_FORMAT
            Param(19, (&raw mut stride).cast()),           // SW_STRIDE
            Param(20, pixels.as_mut_ptr().cast()),         // SW_POINTER
            END,
        ];
        // SAFETY: the buffer has exactly h rows of stride bytes and lives
        // until render returns. libmpv does not retain this pointer.
        if unsafe { (self.api.mpv_render_context_render)(self.renderer, args.as_mut_ptr()) } < 0 {
            return Err("decoder");
        }
        for alpha in pixels.as_mut().iter_mut().skip(3).step_by(4) {
            *alpha = 255;
        }
        Ok(pixels)
    }
}
