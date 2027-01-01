#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Section {
    #[default]
    Home,
    History,
    Groups,
    Sets,
    Monitor,
    #[cfg(feature = "developer-tools")]
    Tools,
    #[cfg(feature = "developer-tools")]
    Store,
    Accounts,
    Sync,
    Settings,
    #[cfg(feature = "developer-tools")]
    Gallery,
}
pub const MENU: &[(Section, &str, &str)] = &[
    (Section::Home, "常用功能", "plugins"),
    (Section::History, "历史记录", "history"),
    (Section::Sets, "直播间组合", "layers"),
    (Section::Groups, "主播分组", "folder"),
    (Section::Monitor, "主播监控", "monitor"),
    #[cfg(feature = "developer-tools")]
    (Section::Tools, "功能中心", "wall"),
    #[cfg(feature = "developer-tools")]
    (Section::Store, "插件商店", "bag"),
    (Section::Accounts, "账号管理", "person"),
    (Section::Sync, "数据同步", "refresh"),
    (Section::Settings, "设置", "settings"),
];
pub const SETTINGS: [&str; 9] = [
    "账号与隐私",
    "数据与同步",
    "播放与画质",
    "直播墙与布局",
    "声音与弹幕",
    "关注与监控",
    "外观与导航",
    "手势与触觉",
    "更新与诊断",
];
// Preserve detail IDs shared by shortcuts, Back, and the settings list.
pub const SETTINGS_GROUPS: [std::ops::Range<usize>; 3] = [0..2, 2..6, 6..9];
pub const MODULES: [&str; 3] = ["最近观看", "直播间组合", "经常观看"];
pub const MODULE_LIMIT: u8 = 16;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Edit {
    Open(Section),
    Detail(usize),
    Back,
    Customize,
    Move(usize),
    Toggle(usize),
    SetLimit(usize, u8),
    Apply,
    Light,
    Labels,
    Order,
    Timeout,
    AutoPicture,
    Reduced,
    #[cfg(feature = "developer-tools")]
    Sample,
    #[cfg(feature = "developer-tools")]
    SampleSize,
    #[cfg(feature = "developer-tools")]
    SampleWidth,
    #[cfg(feature = "developer-tools")]
    SampleBackground,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Preferences {
    pub light: bool,
    pub labels: bool,
    pub reverse: bool,
    pub timeout: u64,
    pub reduced: bool,
    pub auto_picture: bool,
    pub order: [usize; 3],
    pub shown: [bool; 3],
    pub limits: [u8; 3],
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            light: false,
            labels: false,
            reverse: false,
            timeout: 5,
            reduced: false,
            auto_picture: false,
            order: [0, 1, 2],
            shown: [true; 3],
            limits: [12, 12, 16],
        }
    }
}
#[derive(Clone, Default)]
pub struct Profile {
    pub section: Section,
    pub detail: Option<usize>,
    pub prefs: Preferences,
    pub draft: Option<Preferences>,
    #[cfg(feature = "developer-tools")]
    pub sample: bool,
    #[cfg(feature = "developer-tools")]
    pub large: bool,
    #[cfg(feature = "developer-tools")]
    pub narrow: bool,
    #[cfg(feature = "developer-tools")]
    pub bright: bool,
}
impl Profile {
    pub fn edit(&mut self, action: Edit) {
        use Edit::*;
        match action {
            Open(s) => {
                self.section = s;
                self.detail = None;
                self.draft = None;
            }
            Detail(i) => {
                self.section = Section::Settings;
                self.detail = Some(i);
                self.draft = None;
            }
            Back if self.draft.is_some() => self.draft = None,
            Back if self.detail.is_some() => self.detail = None,
            Back => self.section = Section::Home,
            Customize => self.draft = Some(self.prefs),
            Move(i) => {
                if let Some(p) = &mut self.draft {
                    p.order.swap(i, (i + 2) % 3)
                }
            }
            Toggle(i) => {
                if let Some(p) = &mut self.draft {
                    p.shown[i] = !p.shown[i]
                }
            }
            SetLimit(m, count) => {
                if let Some(draft) = &mut self.draft {
                    if m < MODULES.len() && (1..=MODULE_LIMIT).contains(&count) {
                        draft.limits[m] = count;
                    }
                }
            }
            Apply => {
                if let Some(p) = self.draft.take() {
                    self.prefs = p
                }
            }
            Light => self.prefs.light = !self.prefs.light,
            Labels => self.prefs.labels = !self.prefs.labels,
            Order => self.prefs.reverse = !self.prefs.reverse,
            Timeout => {
                self.prefs.timeout = match self.prefs.timeout {
                    5 => 10,
                    10 => 15,
                    _ => 5,
                }
            }
            Reduced => self.prefs.reduced = !self.prefs.reduced,
            AutoPicture => self.prefs.auto_picture = !self.prefs.auto_picture,
            #[cfg(feature = "developer-tools")]
            Sample => self.sample = !self.sample,
            #[cfg(feature = "developer-tools")]
            SampleSize => self.large = !self.large,
            #[cfg(feature = "developer-tools")]
            SampleWidth => self.narrow = !self.narrow,
            #[cfg(feature = "developer-tools")]
            SampleBackground => self.bright = !self.bright,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn editing_is_transactional_and_navigation_preserves_settings() {
        let mut p = Profile::default();
        for a in [Edit::Customize, Edit::Move(1), Edit::Toggle(2), Edit::Back] {
            p.edit(a)
        }
        assert_eq!(p.prefs, Preferences::default());
        for a in [
            Edit::Customize,
            Edit::Move(1),
            Edit::Toggle(2),
            Edit::Apply,
            Edit::Detail(6),
            Edit::Light,
            Edit::Back,
        ] {
            p.edit(a)
        }
        assert_eq!(p.section, Section::Settings);
        assert_eq!(p.detail, None);
        assert_eq!(p.prefs.order, [1, 0, 2]);
        assert_eq!(p.prefs.shown, [true, true, false]);
        assert!(p.prefs.light);
        p.edit(Edit::Back);
        assert_eq!(p.section, Section::Home);
    }
    #[test]
    fn module_limits_follow_their_modules_and_commit_only_on_save() {
        let mut p = Profile::default();
        p.edit(Edit::SetLimit(0, 1));
        p.edit(Edit::Customize);
        p.edit(Edit::SetLimit(0, 3));
        p.edit(Edit::Back);
        assert_eq!(p.prefs.limits, [12, 12, 16]);
        for edit in [
            Edit::Customize,
            Edit::SetLimit(0, 1),
            Edit::Move(1),
            Edit::SetLimit(1, MODULE_LIMIT),
            Edit::Toggle(2),
            Edit::SetLimit(2, 5),
            Edit::SetLimit(1, 0),
            Edit::SetLimit(0, MODULE_LIMIT + 1),
            Edit::SetLimit(3, 1),
            Edit::Apply,
        ] {
            p.edit(edit);
        }
        assert_eq!(p.prefs.order, [1, 0, 2]);
        assert_eq!(p.prefs.limits, [1, MODULE_LIMIT, 5]);
        assert!(!p.prefs.shown[2]);
        p.edit(Edit::Customize);
        p.edit(Edit::SetLimit(1, 2));
        p.edit(Edit::Open(Section::Settings));
        assert_eq!(p.prefs.limits, [1, MODULE_LIMIT, 5]);
        assert_eq!(p.draft, None);
    }

    #[test]
    fn grouped_settings_cover_each_detail_once_and_keep_back_in_the_same_column() {
        let ids: Vec<_> = SETTINGS_GROUPS.into_iter().flatten().collect();
        assert_eq!(ids, (0..SETTINGS.len()).collect::<Vec<_>>());
        let mut p = Profile::default();
        for i in ids {
            p.edit(Edit::Detail(i));
            assert_eq!(p.detail, Some(i));
            p.edit(Edit::Back);
            assert_eq!((p.section, p.detail), (Section::Settings, None));
        }
    }
    #[test]
    fn product_menu_keeps_settings_and_accounts_but_gates_developer_pages() {
        for page in [Section::Accounts, Section::Settings, Section::Home] {
            assert!(MENU.iter().any(|entry| entry.0 == page));
        }
        let has = |name| MENU.iter().any(|entry| entry.1 == name);
        assert_eq!(has("功能中心"), cfg!(feature = "developer-tools"));
        assert_eq!(has("插件商店"), cfg!(feature = "developer-tools"));
    }
    #[cfg(feature = "developer-tools")]
    #[test]
    fn gallery_controls_do_not_change_preferences() {
        let mut p = Profile::default();
        for a in [
            Edit::Sample,
            Edit::SampleSize,
            Edit::SampleWidth,
            Edit::SampleBackground,
        ] {
            p.edit(a)
        }
        assert_eq!(p.prefs, Preferences::default());
    }
}
