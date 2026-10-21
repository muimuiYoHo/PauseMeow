//! 颜色喵 色值只在本模块维护 外面别写裸色值

use eframe::egui::Color32;

pub mod 原子色 {
    use eframe::egui::Color32;

    #[cfg_attr(not(test), allow(dead_code))]
    pub const 白: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);
    #[cfg_attr(not(test), allow(dead_code))]
    pub const 黑: Color32 = Color32::from_rgb(0x00, 0x00, 0x00);

    pub const 主题青: Color32 = Color32::from_rgb(0x00, 0xA1, 0xD6);
    pub const 主题青_浅色: Color32 = Color32::from_rgb(0x00, 0x7C, 0xA6);
    pub const 选中蓝: Color32 = Color32::from_rgb(0x2D, 0x8C, 0xEB);
    pub const 危险红: Color32 = Color32::from_rgb(0xE0, 0x5A, 0x5A);
    pub const 危险红_浅色: Color32 = Color32::from_rgb(0xC0, 0x30, 0x30);

    pub const 深_950: Color32 = Color32::from_rgb(0x12, 0x12, 0x12);
    pub const 深_900: Color32 = Color32::from_rgb(0x16, 0x16, 0x18);
    pub const 深_850: Color32 = Color32::from_rgb(0x1A, 0x1A, 0x1A);
    pub const 深_800: Color32 = Color32::from_rgb(0x1E, 0x1E, 0x1E);
    pub const 深_750: Color32 = Color32::from_rgb(0x23, 0x23, 0x23);
    pub const 深_700: Color32 = Color32::from_rgb(0x26, 0x26, 0x26);
    pub const 深_650: Color32 = Color32::from_rgb(0x2A, 0x2A, 0x2A);
    pub const 深_600: Color32 = Color32::from_rgb(0x2D, 0x2D, 0x2D);
    pub const 深_550: Color32 = Color32::from_rgb(0x2E, 0x2E, 0x2E);
    pub const 深_500: Color32 = Color32::from_rgb(0x33, 0x33, 0x33);
    pub const 深_450: Color32 = Color32::from_rgb(0x38, 0x38, 0x38);
    pub const 深_400: Color32 = Color32::from_rgb(0x3A, 0x3A, 0x3A);
    pub const 深_300: Color32 = Color32::from_rgb(0x45, 0x45, 0x45);
    pub const 深_200: Color32 = Color32::from_rgb(0x4A, 0x4A, 0x4A);
    pub const 深_100: Color32 = Color32::from_rgb(0x8A, 0x8A, 0x8A);
    pub const 深_50: Color32 = Color32::from_rgb(0xD4, 0xD4, 0xD4);
    pub const 深_25: Color32 = Color32::from_rgb(0xDC, 0xDC, 0xDC);

    pub const 浅_25: Color32 = Color32::from_rgb(0xFA, 0xFA, 0xFA);
    pub const 浅_50: Color32 = Color32::from_rgb(0xF6, 0xF6, 0xF7);
    pub const 浅_100: Color32 = Color32::from_rgb(0xEC, 0xEC, 0xEE);
    pub const 浅_150: Color32 = Color32::from_rgb(0xE9, 0xE9, 0xEB);
    pub const 浅_200: Color32 = Color32::from_rgb(0xE4, 0xE4, 0xE6);
    pub const 浅_250: Color32 = Color32::from_rgb(0xDC, 0xDC, 0xDF);
    pub const 浅_300: Color32 = Color32::from_rgb(0xCE, 0xCE, 0xD3);
    pub const 浅_400: Color32 = Color32::from_rgb(0xB8, 0xB8, 0xBE);
    pub const 浅_500: Color32 = Color32::from_rgb(0xA9, 0xA9, 0xB0);
    pub const 浅_600: Color32 = Color32::from_rgb(0x9A, 0x9A, 0xA0);
    pub const 浅_700: Color32 = Color32::from_rgb(0x6B, 0x6B, 0x70);
    pub const 浅_800: Color32 = Color32::from_rgb(0x25, 0x25, 0x28);
    pub const 浅_850: Color32 = Color32::from_rgb(0x33, 0x33, 0x38);
    pub const 浅_窗口背景: Color32 = Color32::from_rgb(0xF2, 0xF2, 0xF4);
}

#[cfg_attr(not(test), allow(dead_code))]
pub mod 派生 {
    use eframe::egui::Color32;

    pub const fn 混合(前景: Color32, 背景: Color32, 前景百分比: u8) -> Color32 {
        let p = if 前景百分比 > 100 { 100 } else { 前景百分比 } as u32;
        let q = 100 - p;
        Color32::from_rgb(
            ((前景.r() as u32 * p + 背景.r() as u32 * q + 50) / 100) as u8,
            ((前景.g() as u32 * p + 背景.g() as u32 * q + 50) / 100) as u8,
            ((前景.b() as u32 * p + 背景.b() as u32 * q + 50) / 100) as u8,
        )
    }

    pub const fn 提亮(c: Color32, 百分比: u8) -> Color32 {
        混合(Color32::WHITE, c, 百分比)
    }

    pub const fn 压暗(c: Color32, 百分比: u8) -> Color32 {
        混合(Color32::BLACK, c, 百分比)
    }
}

pub mod 深色 {
    use eframe::egui::Color32;

    use super::原子色;

    pub const 窗口背景: Color32 = 原子色::深_900;

    pub const 页面底: Color32 = 原子色::深_800;
    pub const 面板底: Color32 = 原子色::深_750;
    pub const 标题栏底: Color32 = 原子色::深_600;
    pub const 控件底: Color32 = 原子色::深_850;
    pub const 交替底: Color32 = 原子色::深_700;
    pub const 悬停底: Color32 = 原子色::深_450;
    pub const 选中底: Color32 = 原子色::深_300;

    pub const 分割条: Color32 = 原子色::深_950;

    pub const 分内线: Color32 = 原子色::深_500;
    pub const 描边: Color32 = 原子色::深_200;
    pub const 分组底: Color32 = 原子色::深_650;
    pub const 分组边: Color32 = 原子色::深_500;

    pub const 预览底: Color32 = 原子色::深_700;

    pub const 文本主色: Color32 = 原子色::深_50;
    pub const 文本次色: Color32 = 原子色::深_100;
    pub const 组名: Color32 = 原子色::深_25;
    pub const 数值: Color32 = Color32::from_rgb(0x6E, 0x96, 0xD8);
    pub const 菱形: Color32 = Color32::from_rgb(0x6A, 0x6A, 0x6A);
    pub const 行悬停: Color32 = 原子色::深_550;
    pub const 组线: Color32 = 原子色::深_400;

    pub const 主题青: Color32 = 原子色::主题青;
    pub const 选中蓝: Color32 = 原子色::选中蓝;
    pub const 危险红: Color32 = 原子色::危险红;
}

pub mod 浅色 {
    use eframe::egui::Color32;

    use super::原子色;

    pub const 窗口背景: Color32 = 原子色::浅_窗口背景;
    pub const 页面底: Color32 = 原子色::浅_25;
    pub const 面板底: Color32 = 原子色::浅_200;
    pub const 标题栏底: Color32 = 原子色::浅_100;
    pub const 控件底: Color32 = 原子色::浅_50;
    pub const 交替底: Color32 = 原子色::浅_150;
    pub const 悬停底: Color32 = 原子色::浅_250;
    pub const 选中底: Color32 = 原子色::浅_300;

    pub const 分割条: Color32 = 原子色::深_850;
    pub const 分内线: Color32 = 原子色::浅_600;
    pub const 描边: Color32 = 原子色::浅_500;
    pub const 分组底: Color32 = 原子色::浅_150;
    pub const 分组边: Color32 = 原子色::浅_400;
    pub const 预览底: Color32 = 原子色::浅_150;

    pub const 文本主色: Color32 = 原子色::浅_800;
    pub const 文本次色: Color32 = 原子色::浅_700;
    pub const 组名: Color32 = 原子色::浅_850;
    pub const 数值: Color32 = Color32::from_rgb(0x2C, 0x54, 0x9E);
    pub const 菱形: Color32 = Color32::from_rgb(0x9A, 0x9A, 0xA2);
    pub const 行悬停: Color32 = 原子色::浅_250;
    pub const 组线: Color32 = 原子色::浅_400;

    pub const 主题青: Color32 = 原子色::主题青_浅色;
    pub const 选中蓝: Color32 = 原子色::选中蓝;
    pub const 危险红: Color32 = 原子色::危险红_浅色;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct 配色 {
    pub 窗口背景: Color32,
    pub 页面底: Color32,
    pub 面板底: Color32,
    pub 标题栏底: Color32,
    pub 控件底: Color32,
    pub 交替底: Color32,
    pub 悬停底: Color32,
    pub 选中底: Color32,
    pub 分割条: Color32,
    pub 分内线: Color32,
    pub 描边: Color32,
    pub 分组底: Color32,
    pub 分组边: Color32,
    pub 预览底: Color32,
    pub 文本主色: Color32,
    pub 文本次色: Color32,
    pub 组名: Color32,
    pub 数值: Color32,
    pub 菱形: Color32,
    pub 行悬停: Color32,
    pub 组线: Color32,
    pub 主题青: Color32,
    pub 选中蓝: Color32,
    pub 危险红: Color32,
}

pub const 深色默认: 配色 = 配色 {
    窗口背景: 深色::窗口背景,
    页面底: 深色::页面底,
    面板底: 深色::面板底,
    标题栏底: 深色::标题栏底,
    控件底: 深色::控件底,
    交替底: 深色::交替底,
    悬停底: 深色::悬停底,
    选中底: 深色::选中底,
    分割条: 深色::分割条,
    分内线: 深色::分内线,
    描边: 深色::描边,
    分组底: 深色::分组底,
    分组边: 深色::分组边,
    预览底: 深色::预览底,
    文本主色: 深色::文本主色,
    文本次色: 深色::文本次色,
    组名: 深色::组名,
    数值: 深色::数值,
    菱形: 深色::菱形,
    行悬停: 深色::行悬停,
    组线: 深色::组线,
    主题青: 深色::主题青,
    选中蓝: 深色::选中蓝,
    危险红: 深色::危险红,
};

pub const 浅色默认: 配色 = 配色 {
    窗口背景: 浅色::窗口背景,
    页面底: 浅色::页面底,
    面板底: 浅色::面板底,
    标题栏底: 浅色::标题栏底,
    控件底: 浅色::控件底,
    交替底: 浅色::交替底,
    悬停底: 浅色::悬停底,
    选中底: 浅色::选中底,
    分割条: 浅色::分割条,
    分内线: 浅色::分内线,
    描边: 浅色::描边,
    分组底: 浅色::分组底,
    分组边: 浅色::分组边,
    预览底: 浅色::预览底,
    文本主色: 浅色::文本主色,
    文本次色: 浅色::文本次色,
    组名: 浅色::组名,
    数值: 浅色::数值,
    菱形: 浅色::菱形,
    行悬停: 浅色::行悬停,
    组线: 浅色::组线,
    主题青: 浅色::主题青,
    选中蓝: 浅色::选中蓝,
    危险红: 浅色::危险红,
};

#[inline]
pub fn 配色(深色: bool) -> 配色 {
    if 深色 {
        深色默认
    } else {
        浅色默认
    }
}

pub fn 带透明(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Color32;

    fn 色(r: u8, g: u8, b: u8) -> Color32 {
        Color32::from_rgb(r, g, b)
    }

    #[test]
    fn 混合_端点与中点_等价color_mix() {
        assert_eq!(派生::混合(原子色::白, 原子色::黑, 0), 原子色::黑);
        assert_eq!(派生::混合(原子色::白, 原子色::黑, 100), 原子色::白);
        assert_eq!(派生::混合(原子色::白, 原子色::黑, 50), 色(128, 128, 128));

        assert_eq!(派生::混合(原子色::白, 原子色::黑, 200), 原子色::白);
    }

    #[test]
    fn 提亮压暗_方向正确() {
        let 基 = 色(100, 100, 100);
        let 亮 = 派生::提亮(基, 50);
        let 暗 = 派生::压暗(基, 50);
        assert!(亮.r() > 基.r(), "{亮:?} 应比 {基:?} 亮");
        assert!(暗.r() < 基.r(), "{暗:?} 应比 {基:?} 暗");
        assert_eq!(派生::提亮(原子色::黑, 100), 原子色::白);
        assert_eq!(派生::压暗(原子色::白, 100), 原子色::黑);
    }

    #[test]
    fn 深浅默认_关键色不同且分割条近黑() {

        for (字段, 深, 浅) in [
            ("窗口背景", 深色默认.窗口背景, 浅色默认.窗口背景),
            ("页面底", 深色默认.页面底, 浅色默认.页面底),
            ("面板底", 深色默认.面板底, 浅色默认.面板底),
            ("文本主色", 深色默认.文本主色, 浅色默认.文本主色),
            ("文本次色", 深色默认.文本次色, 浅色默认.文本次色),
            ("描边", 深色默认.描边, 浅色默认.描边),
        ] {
            assert_ne!(深, 浅, "{字段} 深浅两套不应相同");
        }

        for p in [深色默认, 浅色默认] {
            let c = p.分割条;
            assert!(c.r() < 0x30 && c.g() < 0x30 && c.b() < 0x30, "分割条应近黑：{c:?}");
        }
    }

    #[test]
    fn 带透明_保留RGB替换alpha() {
        let c = 色(0x12, 0x34, 0x56);
        let t = 带透明(c, 128);
        let 原 = c.to_srgba_unmultiplied();
        let 新 = t.to_srgba_unmultiplied();
        assert_eq!((新[0], 新[1], 新[2], 新[3]), (原[0], 原[1], 原[2], 128));
    }

}
