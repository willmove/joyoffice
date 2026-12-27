//! Language tags in Excel number formats affect date labels. They do not
//! switch the workbook's date system or select different decimal separators.

use joysheet_core::date::{MONTHS, WEEKDAYS};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Locale {
    #[default]
    Untagged,
    English,
    Chinese,
    TraditionalChinese,
    Japanese,
    Korean,
}

impl Locale {
    /// Excel accepts hexadecimal Windows LCIDs and language-region tags.
    /// Keep unknown tags and alternate calendars in the original format code.
    pub(crate) fn parse(tag: &str) -> Option<Self> {
        match tag {
            "804" | "0804" | "zh-cn" => Some(Self::Chinese),
            "404" | "0404" | "zh-tw" => Some(Self::TraditionalChinese),
            "409" | "0409" | "809" | "0809" | "en-us" | "en-gb" => Some(Self::English),
            "411" | "0411" | "ja-jp" => Some(Self::Japanese),
            "412" | "0412" | "ko-kr" => Some(Self::Korean),
            _ => None,
        }
    }

    pub(crate) fn month(self, month: u32, width: u8) -> String {
        const CHINESE: [&str; 12] = ["一月", "二月", "三月", "四月", "五月", "六月", "七月", "八月", "九月", "十月", "十一月", "十二月"];
        let index = (month as usize).wrapping_sub(1);
        let name = match self {
            Self::Untagged | Self::English => {
                let name = MONTHS.get(index).copied().unwrap_or("");
                if width == 3 {
                    return name.chars().take(3).collect();
                }
                name.to_string()
            }
            Self::Chinese if width == 3 => format!("{month}月"),
            Self::Chinese | Self::TraditionalChinese => CHINESE.get(index).copied().unwrap_or("").to_string(),
            Self::Japanese | Self::Korean if width == 3 => month.to_string(),
            Self::Japanese => format!("{month}月"),
            Self::Korean => format!("{month}월"),
        };
        if width == 5 { name.chars().take(1).collect() } else { name }
    }

    pub(crate) fn weekday(self, weekday: u32, short: bool, alternate: bool) -> String {
        let index = weekday as usize;
        match (self, alternate) {
            (Self::English, _) | (Self::Untagged, false) => {
                let name = WEEKDAYS.get(index).copied().unwrap_or("");
                if short { name.chars().take(3).collect() } else { name.to_string() }
            }
            (Self::Japanese | Self::Korean, _) => {
                let (days, suffix) = if self == Self::Japanese { ("日月火水木金土", "曜日") } else { ("일월화수목금토", "요일") };
                let Some(day) = days.chars().nth(index) else { return String::new() };
                if short { day.to_string() } else { format!("{day}{suffix}") }
            }
            _ => {
                let Some(day) = "日一二三四五六".chars().nth(index) else { return String::new() };
                let prefix = match (self, short) {
                    (_, false) => "星期",
                    (Self::Chinese, true) => "周",
                    (Self::TraditionalChinese, true) => "週",
                    _ => "", // Untagged aaa on Chinese Excel.
                };
                format!("{prefix}{day}")
            }
        }
    }

    pub(crate) fn meridiem(self, afternoon: bool) -> &'static str {
        let (am, pm) = match self {
            Self::Untagged | Self::English => ("AM", "PM"),
            Self::Chinese | Self::TraditionalChinese => ("上午", "下午"),
            Self::Japanese => ("午前", "午後"),
            Self::Korean => ("오전", "오후"),
        };
        if afternoon { pm } else { am }
    }
}
