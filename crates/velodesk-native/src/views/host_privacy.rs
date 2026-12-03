use crate::app::VeloDeskApp;
use crate::theme;
use crate::updater::{self, DownloadState, UpdateCheckState};
use egui::{Color32, CornerRadius, RichText, Stroke, Ui};
use velodesk_core::config::{clear_unlock_credential, store_unlock_credential};

pub fn render_host_privacy(app: &mut VeloDeskApp, ui: &mut Ui) {
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            render_update_card(app, ui);
            ui.add_space(14.0);

            let Some(snap) = app.host_snapshot() else {
                theme::card_frame().show(ui, |ui| {
                    ui.label(
                        RichText::new("本机被控服务未启用")
                            .size(16.0)
                            .strong()
                            .color(theme::STATUS_AMBER),
                    );
                    if let Some(ref err) = app.host_error {
                        ui.add_space(6.0);
                        ui.label(RichText::new(err).color(theme::TEXT_SECONDARY));
                    }
                });
                return;
            };

            let is_local_host = app.host.is_some();
            let is_ext_svc = app.is_external_service_host();

            // Card 1: Host Identity & Credentials
            theme::card_frame().show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("本机被控凭证")
                            .size(17.0)
                            .strong()
                            .color(theme::TEXT_PRIMARY),
                    );
                    ui.add_space(8.0);
                    let status_text = if let Some(addr) = app.host_bound_addr {
                        format!("运行中  ws://{addr}/ws")
                    } else if is_ext_svc {
                        format!("系统服务运行中 (SYSTEM)  ws://0.0.0.0:{}/ws", snap.listen_port)
                    } else if let Some(ref err) = app.host_error {
                        format!("端口未监听: {err}")
                    } else {
                        format!("正在启动 (端口 {})...", snap.listen_port)
                    };
                    let pill_color = if app.host_bound_addr.is_some() || is_ext_svc {
                        theme::STATUS_ONLINE
                    } else {
                        theme::STATUS_AMBER
                    };
                    egui::Frame::new()
                        .fill(Color32::from_rgb(0xEC, 0xFD, 0xF5))
                        .stroke(Stroke::new(1.0_f32, pill_color))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(egui::Margin::symmetric(8, 3))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(status_text)
                                    .size(12.0)
                                    .monospace()
                                    .color(theme::TEXT_PRIMARY),
                            );
                        });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let count = snap.active_sessions.len();
                        if count > 0 {
                            if is_local_host && ui.add(theme::danger_button("断开全部远控")).clicked() {
                                if let Some(ref host) = app.host {
                                    host.disconnect_all_sessions();
                                    app.notify("已断开所有接入的远控会话");
                                }
                            }
                            ui.label(
                                RichText::new(format!("当前接入: {count} 个会话"))
                                    .strong()
                                    .color(theme::UU_BLUE),
                            );
                        } else {
                            ui.label(
                                RichText::new("当前无远控接入")
                                    .size(12.5)
                                    .color(theme::TEXT_SECONDARY),
                            );
                        }
                    });
                });

                if is_ext_svc {
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(
                            "当前由 VeloDeskHost Windows 系统服务托管，配置文件位于 C:\\ProgramData\\VeloDesk\\host_config.json",
                        )
                        .size(12.0)
                        .color(theme::UU_BLUE_DARK),
                    );
                }

                ui.add_space(12.0);
                egui::Grid::new("host_cred_grid")
                    .num_columns(3)
                    .spacing([16.0, 12.0])
                    .show(ui, |ui| {
                        // Device ID
                        ui.label(RichText::new("本机设备 ID").color(theme::TEXT_SECONDARY));
                        ui.label(
                            RichText::new(&snap.device_id)
                                .monospace()
                                .size(20.0)
                                .strong()
                                .color(theme::UU_BLUE_DARK),
                        );
                        if ui.add(theme::soft_button("复制 ID")).clicked() {
                            ui.ctx().copy_text(snap.device_id.clone());
                            app.notify("已复制本机设备 ID");
                        }
                        ui.end_row();

                        // Temp Code
                        ui.label(RichText::new("临时访问码").color(theme::TEXT_SECONDARY));
                        ui.label(
                            RichText::new(&snap.temp_code)
                                .monospace()
                                .size(20.0)
                                .strong()
                                .color(theme::TEXT_PRIMARY),
                        );
                        ui.horizontal(|ui| {
                            if ui.add(theme::soft_button("复制")).clicked() {
                                ui.ctx().copy_text(snap.temp_code.clone());
                                app.notify("已复制临时访问码");
                            }
                            if ui.add_enabled(is_local_host, egui::Button::new("刷新访问码")).clicked() {
                                if let Some(ref host) = app.host {
                                    match host.rotate_temp_code() {
                                        Ok(code) => {
                                            app.notify(format!("临时访问码已更新为 {code}"))
                                        }
                                        Err(e) => app.notify(format!("刷新失败: {e}")),
                                    }
                                }
                            }
                        });
                        ui.end_row();

                        // Permanent password
                        ui.label(RichText::new("固定访问密码").color(theme::TEXT_SECONDARY));
                        ui.add_enabled(
                            is_local_host,
                            egui::TextEdit::singleline(&mut app.host_perm_password_input)
                                .desired_width(220.0)
                                .password(true)
                                .hint_text(if snap.has_permanent_password {
                                    "已设置（输入新密码可覆盖）"
                                } else {
                                    "未设置（输入后点击保存）"
                                }),
                        );
                        ui.horizontal(|ui| {
                            if ui.add_enabled(is_local_host, theme::primary_button("保存密码")).clicked() {
                                if let Some(ref host) = app.host {
                                    let val = app.host_perm_password_input.trim().to_string();
                                    let arg = if val.is_empty() { None } else { Some(val) };
                                    match host.set_permanent_password(arg) {
                                        Ok(()) => {
                                            app.host_perm_password_input.clear();
                                            app.notify("固定访问密码已更新");
                                        }
                                        Err(e) => app.notify(format!("保存密码失败: {e}")),
                                    }
                                }
                            }
                            if snap.has_permanent_password
                                && ui.add_enabled(is_local_host, egui::Button::new("清除")).clicked()
                            {
                                if let Some(ref host) = app.host {
                                    if host.set_permanent_password(None).is_ok() {
                                        app.notify("已清除固定访问密码");
                                    }
                                }
                            }
                        });
                        ui.end_row();
                    });
            });

            ui.add_space(14.0);

            // Card 2: 3 Privacy Guard Switches
            theme::card_frame().show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("隐私与防窥安全策略")
                            .size(17.0)
                            .strong()
                            .color(theme::TEXT_PRIMARY),
                    );
                    if snap.active_curtain || snap.local_input_blocked {
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new("防窥模式激活中")
                                .strong()
                                .color(theme::STATUS_AMBER),
                        );
                    }
                });
                ui.add_space(10.0);

                let mut cfg = snap.privacy;
                let mut changed = false;

                ui.add_enabled_ui(is_local_host, |ui| {
                    changed |= privacy_switch_row(
                        ui,
                        "被控端防窥黑屏 + 禁键鼠",
                        "远控连入期间遮蔽本机物理屏幕并拦截本机键鼠输入，防止旁人窥视与误操作。",
                        &mut cfg.black_screen_block_input,
                    );
                    ui.separator();

                    changed |= privacy_switch_row(
                        ui,
                        "远程结束后锁屏",
                        "当所有远控会话断开后，自动锁定本机操作系统会话。",
                        &mut cfg.auto_lock_on_disconnect,
                    );
                    ui.separator();

                    changed |= privacy_switch_row(
                        ui,
                        "连入自动解锁",
                        &format!(
                            "远控连接时尝试自动唤醒/解锁系统。（当前状态：{}）",
                            snap.unlock_status.detail
                        ),
                        &mut cfg.auto_unlock_on_connect,
                    );
                });

                if is_local_host && changed {
                    if let Some(ref host) = app.host {
                        match host.update_privacy(cfg) {
                            Ok(_) => app.notify("隐私安全设置已保存"),
                            Err(e) => app.notify(format!("更新隐私设置失败: {e}")),
                        }
                    }
                }

                ui.add_space(8.0);
                ui.add_enabled_ui(is_local_host, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("本地加密解锁凭据（DPAPI / 0600 保护）:")
                                .size(12.5)
                                .color(theme::TEXT_SECONDARY),
                        );
                        ui.add_sized(
                            [180.0, 28.0],
                            egui::TextEdit::singleline(&mut app.host_unlock_secret_input)
                                .password(true)
                                .hint_text(if snap.unlock_status.configured {
                                    "已配置"
                                } else {
                                    "可选系统登录密码"
                                }),
                        );
                        if ui.button("存入").clicked() && !app.host_unlock_secret_input.is_empty() {
                            match store_unlock_credential(&app.host_unlock_secret_input) {
                                Ok(()) => {
                                    app.host_unlock_secret_input.clear();
                                    app.notify("解锁凭据已本地加密保存");
                                }
                                Err(e) => app.notify(format!("保存凭据失败: {e}")),
                            }
                        }
                        if snap.unlock_status.configured && ui.button("清除凭据").clicked() {
                            if clear_unlock_credential().is_ok() {
                                app.notify("已清除本地解锁凭据");
                            }
                        }
                    });
                });
            });

            ui.add_space(14.0);

            // Card 3: Detected Monitors & Encoders
            theme::card_frame().show(ui, |ui| {
                ui.label(
                    RichText::new("本机显示器与编码器探测")
                        .size(17.0)
                        .strong()
                        .color(theme::TEXT_PRIMARY),
                );
                ui.add_space(10.0);

                ui.label(
                    RichText::new(format!("检测到 {} 台显示器", snap.monitors.len()))
                        .strong()
                        .color(theme::TEXT_SECONDARY),
                );
                ui.add_space(6.0);
                for m in &snap.monitors {
                    egui::Frame::new()
                        .fill(theme::BG_CARD_SUBTLE)
                        .stroke(Stroke::new(1.0_f32, theme::BORDER_LIGHT))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(egui::Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(format!("显示器 {}  {}", m.id + 1, m.name))
                                        .strong(),
                                );
                                if m.is_primary {
                                    ui.label(
                                        RichText::new("[主屏]")
                                            .size(12.0)
                                            .color(theme::UU_BLUE),
                                    );
                                }
                                if m.hdr_capable {
                                    ui.label(
                                        RichText::new("[HDR]")
                                            .size(12.0)
                                            .color(theme::STATUS_AMBER),
                                    );
                                }
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.label(
                                            RichText::new(format!(
                                                "{}x{} @ {}Hz  ({:.0}%)",
                                                m.width,
                                                m.height,
                                                m.refresh_hz,
                                                m.scale * 100.0
                                            ))
                                            .monospace()
                                            .size(12.5)
                                            .color(theme::TEXT_SECONDARY),
                                        );
                                    },
                                );
                            });
                        });
                    ui.add_space(4.0);
                }

                ui.add_space(10.0);
                ui.label(
                    RichText::new("可用视频编码器")
                        .strong()
                        .color(theme::TEXT_SECONDARY),
                );
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    for enc in &snap.encoders {
                        let is_hw = enc.contains("nvenc")
                            || enc.contains("qsv")
                            || enc.contains("amf")
                            || enc.contains("vaapi");
                        let (fill, fg) = if is_hw {
                            (theme::UU_BLUE_SOFT, theme::UU_BLUE_DARK)
                        } else {
                            (Color32::from_rgb(0xF1, 0xF5, 0xF9), theme::TEXT_SECONDARY)
                        };
                        egui::Frame::new()
                            .fill(fill)
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(egui::Margin::symmetric(10, 4))
                            .show(ui, |ui| {
                                ui.label(RichText::new(enc).monospace().size(12.5).color(fg));
                            });
                    }
                });
            });
        });
}

fn render_update_card(app: &mut VeloDeskApp, ui: &mut Ui) {
    let mut trigger_check = false;
    let mut trigger_download = None;
    let mut open_page_url: Option<String> = None;

    theme::card_frame().show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("检查更新 (GitHub Releases)")
                    .size(17.0)
                    .strong()
                    .color(theme::TEXT_PRIMARY),
            );
            ui.add_space(8.0);
            egui::Frame::new()
                .fill(theme::UU_BLUE_SOFT)
                .corner_radius(CornerRadius::same(10))
                .inner_margin(egui::Margin::symmetric(8, 3))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(format!("当前版本 v{}", updater::CURRENT_VERSION))
                            .monospace()
                            .size(12.0)
                            .strong()
                            .color(theme::UU_BLUE_DARK),
                    );
                });

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let is_checking = matches!(app.update_state, UpdateCheckState::Checking);
                let btn_label = if is_checking { "正在检查..." } else { "检查更新" };
                if ui
                    .add_enabled(!is_checking, theme::primary_button(btn_label))
                    .clicked()
                {
                    trigger_check = true;
                }

                let page_url = match &app.update_state {
                    UpdateCheckState::Available { info, .. } => info.html_url.clone(),
                    UpdateCheckState::UpToDate { html_url, .. } => html_url.clone(),
                    _ => updater::RELEASES_PAGE_URL.to_string(),
                };
                if ui.add(theme::soft_button("打开发布页")).clicked() {
                    open_page_url = Some(page_url);
                }
            });
        });

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("GitHub 镜像前缀 (可选):")
                    .size(12.5)
                    .color(theme::TEXT_SECONDARY),
            );
            ui.add_sized(
                [300.0, 28.0],
                egui::TextEdit::singleline(&mut app.update_mirror_url)
                    .hint_text("默认直连 GitHub；如国内加速可填 https://gh-proxy.com/"),
            );
            if !app.update_mirror_url.trim().is_empty() && ui.small_button("清空").clicked() {
                app.update_mirror_url.clear();
            }
        });

        match &app.update_state {
            UpdateCheckState::Idle => {
                ui.add_space(6.0);
                ui.label(
                    RichText::new(format!(
                        "仓库: {}  |  点击右侧「检查更新」获取最新版本。",
                        updater::GITHUB_REPO
                    ))
                    .size(12.5)
                    .color(theme::TEXT_SECONDARY),
                );
            }
            UpdateCheckState::Checking => {
                ui.add_space(6.0);
                ui.label(
                    RichText::new("正在从 GitHub Releases 获取最新版本信息...")
                        .size(12.5)
                        .color(theme::UU_BLUE_DARK),
                );
            }
            UpdateCheckState::UpToDate { latest_tag, .. } => {
                ui.add_space(6.0);
                ui.label(
                    RichText::new(format!("当前已是最新版本 ({latest_tag})。"))
                        .size(13.0)
                        .strong()
                        .color(theme::STATUS_ONLINE),
                );
            }
            UpdateCheckState::Error(err) => {
                ui.add_space(6.0);
                ui.label(
                    RichText::new(format!("检查更新失败: {err}"))
                        .size(12.5)
                        .color(theme::STATUS_DANGER),
                );
            }
            UpdateCheckState::Available {
                info,
                matched_asset,
            } => {
                ui.add_space(8.0);
                egui::Frame::new()
                    .fill(theme::BG_CARD_SUBTLE)
                    .stroke(Stroke::new(1.0_f32, theme::BORDER_LIGHT))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!("发现新版本: {}", info.tag_name))
                                    .size(14.5)
                                    .strong()
                                    .color(theme::UU_BLUE_DARK),
                            );
                            if !info.published_at.is_empty() {
                                ui.label(
                                    RichText::new(format!("发布时间: {}", info.published_at))
                                        .size(12.0)
                                        .color(theme::TEXT_SECONDARY),
                                );
                            }
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let downloading = matches!(
                                        app.update_download,
                                        DownloadState::Downloading { .. }
                                    );
                                    if let Some(asset) = matched_asset {
                                        let size_mb = asset.size as f64 / (1024.0 * 1024.0);
                                        let label = if downloading {
                                            "正在下载...".to_string()
                                        } else if size_mb > 0.1 {
                                            format!("下载更新 ({:.1} MB)", size_mb)
                                        } else {
                                            "下载更新".to_string()
                                        };
                                        if ui
                                            .add_enabled(!downloading, theme::primary_button(&label))
                                            .on_hover_text(format!(
                                                "下载 {} 到系统下载目录",
                                                asset.name
                                            ))
                                            .clicked()
                                        {
                                            trigger_download = Some(asset.clone());
                                        }
                                    } else {
                                        ui.label(
                                            RichText::new("未匹配到本机平台安装包，请点击「打开发布页」")
                                                .size(12.0)
                                                .color(theme::STATUS_AMBER),
                                        );
                                    }
                                },
                            );
                        });

                        if !info.body.trim().is_empty() {
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new("更新说明:")
                                    .size(12.0)
                                    .strong()
                                    .color(theme::TEXT_SECONDARY),
                            );
                            egui::ScrollArea::vertical()
                                .id_salt("release_notes_scroll")
                                .max_height(110.0)
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new(info.body.trim())
                                            .size(12.5)
                                            .color(theme::TEXT_PRIMARY),
                                    );
                                });
                        }
                    });
            }
        }

        match &app.update_download {
            DownloadState::Idle => {}
            DownloadState::Downloading { file_name } => {
                ui.add_space(6.0);
                ui.label(
                    RichText::new(format!("正在下载更新包 {file_name} 到系统下载目录..."))
                        .size(12.5)
                        .color(theme::UU_BLUE_DARK),
                );
            }
            DownloadState::Downloaded { path } => {
                ui.add_space(6.0);
                ui.label(
                    RichText::new(format!("下载完成: {}", path.display()))
                        .size(12.5)
                        .strong()
                        .color(theme::STATUS_ONLINE),
                );
            }
            DownloadState::Error(err) => {
                ui.add_space(6.0);
                ui.label(
                    RichText::new(format!("下载更新失败: {err}"))
                        .size(12.5)
                        .color(theme::STATUS_DANGER),
                );
            }
        }
    });

    if trigger_check {
        app.check_for_updates(ui.ctx());
    }
    if let Some(asset) = trigger_download {
        app.download_selected_update(ui.ctx(), asset);
    }
    if let Some(url) = open_page_url {
        if let Err(e) = updater::open_release_page(&url) {
            app.notify(e);
        }
    }
}

fn privacy_switch_row(ui: &mut Ui, title: &str, desc: &str, value: &mut bool) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(RichText::new(title).strong().color(theme::TEXT_PRIMARY));
            ui.label(RichText::new(desc).size(12.5).color(theme::TEXT_SECONDARY));
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let label = if *value { "已开启" } else { "已关闭" };
            let btn = if *value {
                egui::Button::new(RichText::new(label).color(Color32::WHITE).strong())
                    .fill(theme::UU_BLUE)
                    .stroke(Stroke::NONE)
                    .corner_radius(CornerRadius::same(14))
            } else {
                egui::Button::new(RichText::new(label).color(theme::TEXT_SECONDARY))
                    .fill(Color32::from_rgb(0xE2, 0xE8, 0xF0))
                    .stroke(Stroke::NONE)
                    .corner_radius(CornerRadius::same(14))
            };
            if ui.add_sized([74.0, 28.0], btn).clicked() {
                *value = !*value;
                changed = true;
            }
        });
    });
    changed
}
