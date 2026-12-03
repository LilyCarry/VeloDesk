use crate::app::{ConnectRequest, VeloDeskApp};
use crate::probe::DeviceProbeState;
use crate::theme;
use egui::{Color32, CornerRadius, Margin, RichText, Stroke, Ui, Vec2};
use velodesk_core::config::SavedDevice;
use velodesk_proto::{StreamProfilePreset, VideoCodec};

pub fn preset_label(preset: StreamProfilePreset) -> &'static str {
    match preset {
        StreamProfilePreset::WeakNet => "弱网省流 (720P 15fps)",
        StreamProfilePreset::Balanced => "均衡流畅 (1080P 30fps)",
        StreamProfilePreset::DormLan => "局域网超清 (原生 60fps)",
        StreamProfilePreset::Custom => "自定义画质",
    }
}

pub fn preset_from_str(s: &str) -> StreamProfilePreset {
    match s {
        "weak_net" | "WeakNet" => StreamProfilePreset::WeakNet,
        "dorm_lan" | "DormLan" => StreamProfilePreset::DormLan,
        "custom" | "Custom" => StreamProfilePreset::Custom,
        _ => StreamProfilePreset::Balanced,
    }
}

pub fn preset_to_str(p: StreamProfilePreset) -> &'static str {
    match p {
        StreamProfilePreset::WeakNet => "weak_net",
        StreamProfilePreset::Balanced => "balanced",
        StreamProfilePreset::DormLan => "dorm_lan",
        StreamProfilePreset::Custom => "custom",
    }
}

pub fn codec_label(codec: VideoCodec) -> &'static str {
    match codec {
        VideoCodec::H264 => "H.264",
        VideoCodec::Hevc => "HEVC (H.265)",
        VideoCodec::HevcHdr10 => "HEVC HDR10",
        VideoCodec::Mjpeg => "MJPEG (纯 Rust)",
    }
}

pub fn render_home(app: &mut VeloDeskApp, ui: &mut Ui) {
    let mut pending_connect: Option<ConnectRequest> = None;
    let mut delete_idx: Option<usize> = None;

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_space(4.0);

            // Section 1: Quick Connect Card
            theme::card_frame().show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("快速直连")
                            .size(17.0)
                            .strong()
                            .color(theme::TEXT_PRIMARY),
                    );
                    ui.label(
                        RichText::new("支持局域网 IP / Tailscale (100.x.y.z:19770)")
                            .size(12.5)
                            .color(theme::TEXT_SECONDARY),
                    );
                });
                ui.add_space(10.0);

                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("目标地址").color(theme::TEXT_SECONDARY));
                    ui.add_sized(
                        [230.0, 32.0],
                        egui::TextEdit::singleline(&mut app.quick_addr)
                            .hint_text("100.x.y.z:19770 或 127.0.0.1:19770"),
                    );

                    ui.add_space(8.0);
                    ui.label(RichText::new("访问密码").color(theme::TEXT_SECONDARY));
                    ui.add_sized(
                        [140.0, 32.0],
                        egui::TextEdit::singleline(&mut app.quick_code)
                            .password(true)
                            .hint_text("临时码或固定密码"),
                    );

                    ui.add_space(8.0);
                    ui.label(RichText::new("画质预设").color(theme::TEXT_SECONDARY));
                    egui::ComboBox::from_id_salt("quick_preset_combo")
                        .selected_text(preset_label(app.quick_preset))
                        .width(175.0)
                        .show_ui(ui, |ui| {
                            for p in [
                                StreamProfilePreset::WeakNet,
                                StreamProfilePreset::Balanced,
                                StreamProfilePreset::DormLan,
                                StreamProfilePreset::Custom,
                            ] {
                                ui.selectable_value(&mut app.quick_preset, p, preset_label(p));
                            }
                        });

                    ui.add_space(8.0);
                    ui.label(RichText::new("解码").color(theme::TEXT_SECONDARY));
                    egui::ComboBox::from_id_salt("quick_codec_combo")
                        .selected_text(codec_label(app.quick_codec))
                        .width(120.0)
                        .show_ui(ui, |ui| {
                            for c in [VideoCodec::H264, VideoCodec::Mjpeg, VideoCodec::Hevc] {
                                ui.selectable_value(&mut app.quick_codec, c, codec_label(c));
                            }
                        });
                });

                ui.add_space(10.0);
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_sized([116.0, 34.0], theme::primary_button("进入桌面"))
                        .clicked()
                    {
                        pending_connect = Some(ConnectRequest {
                            device_name: app.quick_name_or_addr(),
                            addr: app.quick_addr.clone(),
                            access_code: app.quick_code.clone(),
                            preset: app.quick_preset,
                            codec: app.quick_codec,
                            view_only: false,
                            open_terminal: false,
                        });
                    }

                    if ui
                        .add_sized([92.0, 34.0], theme::soft_button("仅观看"))
                        .clicked()
                    {
                        pending_connect = Some(ConnectRequest {
                            device_name: app.quick_name_or_addr(),
                            addr: app.quick_addr.clone(),
                            access_code: app.quick_code.clone(),
                            preset: app.quick_preset,
                            codec: app.quick_codec,
                            view_only: true,
                            open_terminal: false,
                        });
                    }

                    if ui
                        .add_sized([92.0, 34.0], theme::soft_button("远程终端"))
                        .clicked()
                    {
                        pending_connect = Some(ConnectRequest {
                            device_name: app.quick_name_or_addr(),
                            addr: app.quick_addr.clone(),
                            access_code: app.quick_code.clone(),
                            preset: app.quick_preset,
                            codec: app.quick_codec,
                            view_only: false,
                            open_terminal: true,
                        });
                    }

                    ui.add_space(8.0);
                    ui.add_sized(
                        [140.0, 32.0],
                        egui::TextEdit::singleline(&mut app.quick_alias)
                            .hint_text("设备备注名（可选）"),
                    );
                    if ui.add_sized([88.0, 34.0], egui::Button::new("保存设备")).clicked() {
                        app.save_quick_device(ui.ctx());
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if let Some(snap) = app.host_snapshot() {
                            if ui
                                .button("填入本机测试")
                                .on_hover_text("填入本机 127.0.0.1 端口和临时访问码以便本地自测")
                                .clicked()
                            {
                                app.quick_addr = format!("127.0.0.1:{}", snap.listen_port);
                                app.quick_code = snap.temp_code;
                                app.quick_alias = format!("{} (本机)", snap.host_name);
                            }
                        }
                    });
                });
            });

            ui.add_space(16.0);

            // Section 2: Saved Devices Grid Header
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("可控设备 ({})", app.devices.len()))
                        .size(18.0)
                        .strong()
                        .color(theme::TEXT_PRIMARY),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("重新加载列表").clicked() {
                        app.reload_devices(ui.ctx());
                    }
                    if ui.button("刷新状态").clicked() {
                        app.trigger_device_probes(ui.ctx(), true);
                    }
                });
            });
            ui.add_space(10.0);

            if app.devices.is_empty() {
                theme::card_frame().show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.add_space(20.0);
                        ui.label(
                            RichText::new("尚未保存任何可控设备")
                                .size(15.0)
                                .strong()
                                .color(theme::TEXT_PRIMARY),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(
                                "在上方输入目标设备的局域网或 Tailscale 地址与密码，点击「保存设备」即可加入列表。",
                            )
                            .color(theme::TEXT_SECONDARY),
                        );
                        ui.add_space(20.0);
                    });
                });
            } else {
                let avail_w = ui.available_width();
                let cols = ((avail_w / 330.0).floor() as usize).clamp(1, 3);
                let spacing = 12.0;
                let card_w = ((avail_w - spacing * (cols as f32 - 1.0)) / cols as f32).max(260.0);

                for row_chunk in app.devices.chunks(cols).enumerate() {
                    let (row_idx, chunk) = row_chunk;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = spacing;
                        for (col_idx, dev) in chunk.iter().enumerate() {
                            let idx = row_idx * cols + col_idx;
                            ui.allocate_ui_with_layout(
                                Vec2::new(card_w, 214.0),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    render_device_card(
                                        ui,
                                        dev,
                                        app.device_probes.get(&dev.id),
                                        app.quick_codec,
                                        &mut pending_connect,
                                        &mut delete_idx,
                                        idx,
                                    );
                                },
                            );
                        }
                    });
                    ui.add_space(spacing);
                }
            }
        });

    if let Some(idx) = delete_idx {
        app.delete_device(idx);
    }
    if let Some(req) = pending_connect {
        app.start_session(ui.ctx(), req);
    }
}

fn device_connect_addr(dev: &SavedDevice) -> String {
    if !dev.direct_addr.trim().is_empty() {
        dev.direct_addr.clone()
    } else if let Some(ref relay) = dev.relay_url {
        let base = relay.trim().trim_end_matches('/');
        if !base.is_empty() && !dev.device_id.trim().is_empty() {
            return format!("{base}/ws/client/{}", dev.device_id.trim());
        }
        base.to_string()
    } else {
        String::new()
    }
}

fn render_device_card(
    ui: &mut Ui,
    dev: &SavedDevice,
    probe_state: Option<&DeviceProbeState>,
    default_codec: VideoCodec,
    pending_connect: &mut Option<ConnectRequest>,
    delete_idx: &mut Option<usize>,
    idx: usize,
) {
    let (dot_color, status_text, os_text, mon_count) = match probe_state {
        Some(DeviceProbeState::Online {
            rtt_ms,
            os,
            monitor_count,
            ..
        }) => {
            let eff_os = if os.is_empty() {
                dev.os.clone()
            } else {
                os.clone()
            };
            (
                theme::STATUS_ONLINE,
                format!("在线 · {}ms · {}屏", rtt_ms, monitor_count),
                eff_os,
                *monitor_count,
            )
        }
        Some(DeviceProbeState::Offline) => (
            Color32::from_rgb(0x94, 0xA3, 0xB8),
            "离线".to_string(),
            dev.os.clone(),
            dev.monitor_count.max(1),
        ),
        Some(DeviceProbeState::Probing) | None => (
            theme::STATUS_AMBER,
            "检测中".to_string(),
            dev.os.clone(),
            dev.monitor_count.max(1),
        ),
    };

    egui::Frame::new()
        .fill(theme::BG_CARD)
        .stroke(Stroke::new(1.0_f32, theme::BORDER_LIGHT))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());

            // Stylized UU blue desktop preview banner
            let banner_size = Vec2::new(ui.available_width(), 74.0);
            let (rect, _resp) = ui.allocate_exact_size(banner_size, egui::Sense::hover());
            let painter = ui.painter();
            painter.rect_filled(rect, CornerRadius::same(10), Color32::from_rgb(0x1E, 0x5B, 0xD8));
            // Subtle geometric wave accent inside wallpaper
            let accent_rect = egui::Rect::from_min_max(
                egui::pos2(rect.left() + rect.width() * 0.45, rect.top()),
                rect.max,
            );
            painter.rect_filled(
                accent_rect,
                CornerRadius::same(10),
                Color32::from_rgba_unmultiplied(0x29, 0x79, 0xFF, 160),
            );

            // Top-left dark pill badge with real online/offline/RTT status
            let status_font = egui::FontId::proportional(11.5);
            let status_galley =
                painter.layout_no_wrap(status_text, status_font, Color32::WHITE);
            let pill_w = (status_galley.size().x + 26.0)
                .max(56.0)
                .min(rect.width() - 16.0);
            let pill_rect = egui::Rect::from_min_size(
                rect.min + Vec2::new(8.0, 8.0),
                Vec2::new(pill_w, 22.0),
            );
            painter.rect_filled(
                pill_rect,
                CornerRadius::same(11),
                Color32::from_rgba_unmultiplied(0x11, 0x18, 0x27, 200),
            );
            painter.circle_filled(
                pill_rect.left_center() + Vec2::new(10.0, 0.0),
                3.5,
                dot_color,
            );
            painter.galley(
                egui::pos2(
                    pill_rect.left() + 18.0,
                    pill_rect.center().y - status_galley.size().y * 0.5,
                ),
                status_galley,
                Color32::WHITE,
            );

            // OS & monitor tag bottom-left
            let os_label = if os_text.is_empty() {
                "DESKTOP".to_string()
            } else {
                os_text.to_uppercase()
            };
            painter.text(
                rect.left_bottom() + Vec2::new(10.0, -10.0),
                egui::Align2::LEFT_BOTTOM,
                format!("{}  |  {} 屏", os_label, mon_count),
                egui::FontId::proportional(11.5),
                Color32::from_rgba_unmultiplied(255, 255, 255, 220),
            );

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(&dev.name)
                        .size(15.5)
                        .strong()
                        .color(theme::TEXT_PRIMARY),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("删除").size(12.0).color(theme::STATUS_DANGER),
                            )
                            .fill(Color32::from_rgb(0xFE, 0xF2, 0xF2))
                            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(0xFE, 0xCA, 0xCA)))
                            .corner_radius(CornerRadius::same(6)),
                        )
                        .clicked()
                    {
                        *delete_idx = Some(idx);
                    }
                });
            });

            let addr_display = if !dev.direct_addr.trim().is_empty() {
                dev.direct_addr.clone()
            } else if let Some(ref relay) = dev.relay_url {
                format!("中继: {relay}")
            } else {
                "未配置地址".to_string()
            };
            ui.label(
                RichText::new(addr_display)
                    .monospace()
                    .size(12.5)
                    .color(theme::TEXT_SECONDARY),
            );

            let connect_addr = device_connect_addr(dev);
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let preset = preset_from_str(&dev.preferred_preset);
                if ui.add(theme::primary_button("进入桌面")).clicked() {
                    *pending_connect = Some(ConnectRequest {
                        device_name: dev.name.clone(),
                        addr: connect_addr.clone(),
                        access_code: dev.access_code.clone(),
                        preset,
                        codec: default_codec,
                        view_only: false,
                        open_terminal: false,
                    });
                }
                if ui.add(theme::soft_button("仅观看")).clicked() {
                    *pending_connect = Some(ConnectRequest {
                        device_name: dev.name.clone(),
                        addr: connect_addr.clone(),
                        access_code: dev.access_code.clone(),
                        preset,
                        codec: default_codec,
                        view_only: true,
                        open_terminal: false,
                    });
                }
                if ui.button("终端").clicked() {
                    *pending_connect = Some(ConnectRequest {
                        device_name: dev.name.clone(),
                        addr: connect_addr,
                        access_code: dev.access_code.clone(),
                        preset,
                        codec: default_codec,
                        view_only: false,
                        open_terminal: true,
                    });
                }
            });
        });
}
