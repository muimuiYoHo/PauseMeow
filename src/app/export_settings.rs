//! 导出设置组喵 视频音频都在这一块

use super::*;

impl App {

    pub(super) fn 导出设置_视频(&mut self, ui: &mut egui::Ui) {
        {
            let 名: Vec<&str> = engine::export::编码格式表
                .iter()
                .map(|f| f.取名称())
                .collect();
            let 说: Vec<&str> = engine::export::编码格式表
                .iter()
                .map(|f| f.取说明())
                .collect();
            if let Some(i) = crate::theme::属性下拉(
                ui,
                T::参数_编码格式行,
                &名,
                self.编码格式,
                &说,
                T::说明_编码格式,
                false,
                &[],
            ) {
                self.编码格式 = i;
                self.selftest
                    .mark("编码格式下拉", engine::export::编码格式表[i].取名称());
                self.存性能设置();
            }
        }
        {

            let 名: Vec<String> = engine::export::导出硬件表
                .iter()
                .map(|h| h.取显示名())
                .collect();
            let 名: Vec<&str> = 名.iter().map(String::as_str).collect();
            let 说: Vec<&str> =
                engine::export::导出硬件表.iter().map(|h| h.取说明()).collect();

            let 禁项: Vec<usize> = engine::export::导出硬件表
                .iter()
                .enumerate()
                .filter(|(_, h)| !h.判断是否可用())
                .map(|(i, _)| i)
                .collect();
            if let Some(i) = crate::theme::属性下拉(
                ui,
                "导出硬件",
                &名,
                self.导出硬件,
                &说,
                T::说明_导出硬件,
                false,
                &禁项,
            ) {
                self.导出硬件 = i;
                self.selftest
                    .mark("导出硬件下拉", engine::export::导出硬件表[i].取短名());
                self.存性能设置();

                if engine::export::导出硬件表[i] == engine::export::导出硬件::DLSS
                    && !engine::dlss::本地引擎().is_file()
                {
                    std::thread::spawn(move || match engine::dlss::确保引擎() {
                        Ok(true) => 码::记日志(码::超分引擎已复制, ""),
                        Ok(false) => {}
                        Err(e) => {
                            码::记日志(码::超分引擎复制失败, format!("AI 超分引擎复制失败：{e}"))
                        }
                    });
                }
            }
        }

        {
            let dlss = engine::export::导出硬件表.get(self.导出硬件)
                == Some(&engine::export::导出硬件::DLSS);
            let 名: Vec<&str> = engine::export::编码效率表
                .iter()
                .map(|m| m.取名称())
                .collect();
            let 说: Vec<&str> = engine::export::编码效率表
                .iter()
                .map(|m| m.取说明())
                .collect();
            let 浮层 = if dlss {
                format!(
                    "{}\n\n【当前不可用】DLSS 超分/插帧必须重新编码（无法关键帧直通）——已自动使用「视觉无损」",
                    T::说明_编码效率
                )
            } else {
                T::说明_编码效率.to_owned()
            };
            if let Some(i) = crate::theme::属性下拉(
                ui,
                T::参数_编码效率行,
                &名,
                if dlss { 1 } else { self.编码效率 },
                &说,
                &浮层,
                dlss,
                &[],
            ) {
                self.编码效率 = i;
                self.selftest.mark(
                    "编码效率选择",
                    engine::export::编码效率表[i].取名称(),
                );
                self.存性能设置();
            }
        }

        {
            let dlss = engine::export::导出硬件表.get(self.导出硬件)
                == Some(&engine::export::导出硬件::DLSS);
            let 名: Vec<&str> = engine::export::超分倍数表
                .iter()
                .map(|m| m.取名称())
                .collect();
            let 说: Vec<&str> = engine::export::超分倍数表
                .iter()
                .map(|m| m.取说明())
                .collect();
            let 浮层 = if dlss {
                T::说明_超分分辨率.to_owned()
            } else {
                format!("【当前不可用】{}", T::超分插帧_禁用于)
            };
            if let Some(i) = crate::theme::属性下拉(
                ui,
                T::参数_超分分辨率行,
                &名,
                self.超分倍数,
                &说,
                &浮层,
                !dlss,
                &[],
            ) {
                self.超分倍数 = i;
                self.selftest
                    .mark("超分分辨率", engine::export::超分倍数表[i].取名称());
                self.存性能设置();
            }
        }
        {
            let dlss = engine::export::导出硬件表.get(self.导出硬件)
                == Some(&engine::export::导出硬件::DLSS);
            let 名: Vec<&str> = engine::export::插帧表
                .iter()
                .map(|m| m.取名称())
                .collect();
            let 说: Vec<&str> = engine::export::插帧表
                .iter()
                .map(|m| m.取说明())
                .collect();
            let 浮层 = if dlss {
                T::说明_插帧帧率.to_owned()
            } else {
                format!("【当前不可用】{}", T::超分插帧_禁用于)
            };
            if let Some(i) = crate::theme::属性下拉(
                ui,
                T::参数_插帧帧率行,
                &名,
                self.插帧帧率,
                &说,
                &浮层,
                !dlss,
                &[],
            ) {
                self.插帧帧率 = i;
                self.selftest
                    .mark("插帧帧率", engine::export::插帧表[i].取名称());
                self.存性能设置();
            }
        }

        {
            let 帧生 = engine::dlss::判断帧生成引擎是否可用();
            let dlaa = engine::dlss::判断DLAA引擎是否可用();
            let 齐 = 帧生 && dlaa;
            let mut 触发下载 = false;
            ui.horizontal(|ui| {
                ui.add_space(26.0);
                ui.label(
                    egui::RichText::new(T::参数_AI引擎行)
                        .color(crate::theme::弱文字色(ui))
                        .size(12.5),
                );
                ui.with_layout(
                    egui::Layout::right_to_left(egui::Align::Center),
                    |ui| {
                        if let Some((_名, 已, 总)) = &self.dlss下载 {
                            ui.spinner();
                            if *总 > 0 {
                                crate::theme::下载进度条(ui, *已, *总);
                            } else {
                                ui.label("下载准备中…");
                            }
                        } else if !齐 {
                            if ui
                                .button(T::AI引擎_下载按钮)
                                .on_hover_text("从云端下载缺失的 AI 引擎")
                                .clicked()
                            {
                                触发下载 = true;
                            }
                        }
                        let 色 = if 齐 {
                            egui::Color32::from_rgb(80, 190, 110)
                        } else {
                            egui::Color32::from_rgb(230, 170, 70)
                        };
                        ui.colored_label(色, T::AI引擎_状态(帧生, dlaa))
                            .on_hover_text(T::AI引擎_提示(帧生, dlaa));
                    },
                );
            });
            if 触发下载 {
                self.开始下载dlss缺失();
            }
        }
    }

    pub(super) fn 导出设置_音频(&mut self, ui: &mut egui::Ui) {
        if let Some(i) = crate::theme::属性开关(
            ui,
            "保留音频",
            &["开", "关"],
            if self.keep_audio { 0 } else { 1 },
            T::说明_音频,
            false,
        ) {
            self.keep_audio = i == 0;
        }
        self.存性能设置();

        {
            let 卡因 = if self.keep_audio {
                None
            } else {
                Some(T::音频处理_禁用于_音频关)
            };

            let 浮层 = match 卡因.filter(|f| !f.is_empty()) {
                Some(因) => format!("【当前不可用】{因}\n\n{}", T::说明_音频处理),
                None => T::说明_音频处理.to_owned(),
            };
            if let Some(i) = crate::theme::属性下拉(
                ui,
                T::参数_音频处理行,
                &T::参数_音频处理_选项,
                if self.音频完整导出 { 1 } else { 0 },
                &[],
                &浮层,
                卡因.is_some(),
                &[],
            ) {
                self.音频完整导出 = i == 1;
                self.selftest.mark(
                    "音频处理方式",
                    T::参数_音频处理_选项[i.min(1)],
                );
                self.存性能设置();
            }
        }

        {
            let 卡因 = if !self.keep_audio {
                Some(T::音频处理_禁用于_音频关)
            } else if !self.音频完整导出 {
                Some(T::音频格式_禁用于_非完整导出)
            } else {
                None
            };
            let 名: Vec<&str> = engine::export::音频格式表
                .iter()
                .map(|f| f.名称)
                .collect();

            let 浮层 = match 卡因.filter(|f| !f.is_empty()) {
                Some(因) if !T::说明_音频格式.is_empty() => {
                    format!("【当前不可用】{因}\n\n{}", T::说明_音频格式)
                }
                Some(因) => format!("【当前不可用】{因}"),
                None => T::说明_音频格式.to_owned(),
            };
            if let Some(i) = crate::theme::属性下拉(
                ui,
                T::参数_音频格式行,
                &名,
                self.音频导出格式.min(名.len().saturating_sub(1)),
                &[],
                &浮层,
                卡因.is_some(),
                &[],
            ) {
                self.音频导出格式 = i.min(名.len().saturating_sub(1));
                self.selftest
                    .mark("音频导出格式", engine::export::音频格式表[self.音频导出格式].名称);
                self.存性能设置();
            }
        }
    }
}
