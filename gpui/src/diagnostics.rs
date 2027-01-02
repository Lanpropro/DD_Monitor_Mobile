use serde::Deserialize;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Control {
    Begin,
    Mark,
    Stop,
    Preview,
    Clear,
    Fps,
    Decoder,
    Network,
    Bounds,
    Touch,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Report {
    active: bool,
    count: usize,
    message: String,
    samples: Vec<Output>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Output {
    slot: usize,
    fps: Option<i32>,
    decoder: usize,
    width: u32,
    height: u32,
    dropped: u32,
    buffer: u32,
    lookup: u64,
}

#[derive(Default)]
pub struct Diagnostics {
    report: Report,
    pub fps: bool,
    pub decoder: bool,
    pub network: bool,
    pub bounds: bool,
    pub touch: bool,
}
impl Diagnostics {
    pub fn active(&self) -> bool {
        self.report.active
    }
    pub fn count(&self) -> usize {
        self.report.count
    }
    pub fn message(&self) -> &str {
        &self.report.message
    }
    pub fn update(&mut self, data: &str) {
        if let Ok(report) = serde_json::from_str::<Report>(data) {
            if !report.active {
                *self = Self::default();
            }
            self.report = report;
        }
    }
    pub fn control(&mut self, control: Control) -> Option<&'static str> {
        use Control::*;
        match control {
            Begin if !self.active() => return Some("diagnostic:begin"),
            Mark if self.active() => return Some("diagnostic:mark"),
            Stop if self.active() => return Some("diagnostic:stop"),
            Preview if !self.active() && self.count() > 0 => return Some("diagnostic:preview"),
            Clear if !self.active() => return Some("diagnostic:clear"),
            _ if !self.active() => return None,
            Fps => self.fps = !self.fps,
            Decoder => self.decoder = !self.decoder,
            Network => self.network = !self.network,
            Bounds => self.bounds = !self.bounds,
            Touch => self.touch = !self.touch,
            _ => (),
        }
        None
    }
    pub fn label(&self, slot: usize) -> String {
        if !self.active() {
            return String::new();
        }
        let mut parts = Vec::new();
        if let Some(s) = self.report.samples.iter().find(|s| s.slot == slot + 1) {
            if self.fps {
                if let Some(rate) = s.fps.filter(|x| *x >= 0) {
                    parts.push(format!("{rate} fps · 丢 {} 帧", s.dropped))
                }
            }
            if self.decoder && s.width > 0 {
                let kind = match s.decoder {
                    1 => "软件",
                    2 => "模拟器",
                    3 => "平台",
                    _ => "未知",
                };
                parts.push(format!("{}×{} · {kind}", s.width, s.height));
            }
            if self.network {
                parts.push(format!("缓冲 {} ms", s.buffer));
                if s.lookup > 0 {
                    parts.push(format!("取流 {} ms", s.lookup));
                }
            }
        }
        parts.join("  ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn overlay_is_opt_in_per_slot_and_cleared_on_stop() {
        let mut d = Diagnostics::default();
        assert!(d.control(Control::Preview).is_none());
        d.update(r#"{"active":true,"samples":[{"slot":2,"fps":29,"width":854,"height":480,"decoder":2,"buffer":1450,"lookup":220}]}"#);
        assert!(d.label(1).is_empty());
        for c in [
            Control::Fps,
            Control::Decoder,
            Control::Network,
            Control::Touch,
        ] {
            d.control(c);
        }
        assert!(d.label(0).is_empty());
        assert!(
            d.label(1).contains("29 fps")
                && d.label(1).contains("854×480")
                && d.label(1).contains("220 ms")
        );
        assert!(d.control(Control::Clear).is_none());
        d.update(r#"{"active":false,"count":15}"#);
        assert!(!d.touch && d.label(1).is_empty());
        assert_eq!(d.control(Control::Preview), Some("diagnostic:preview"));
    }
}
