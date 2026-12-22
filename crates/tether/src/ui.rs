use std::time::{Duration, Instant};

use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Cell, Clear, Paragraph, Row, Table, Wrap},
};
use synapse::{CalibrationResult, ControlMode, SomaLogLevel, SomaState};

use crate::app::{
    App, LEG_SERVO_COUNT, LinkHealth, LogSource, SERVO_META, VX_LIMITS, VY_LIMITS, YAW_LIMITS,
    calibration_pose_label, format_calibration_result,
};

pub fn draw(frame: &mut Frame, app: &App) {
    let now = Instant::now();
    let area = frame.area();
    let wide = area.width >= 112;
    let servo_height = if wide { 9 } else { 12 };

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),            // Header
            Constraint::Length(9),            // Velocity + Calibration
            Constraint::Length(servo_height), // 15-Servo Telemetry
            Constraint::Min(5),               // Live soma logs
            Constraint::Length(1),            // Footer shortcuts
        ])
        .split(area);

    draw_header(frame, chunks[0], app, now);
    draw_top_panels(frame, chunks[1], app);
    draw_servos(frame, chunks[2], app, wide);
    draw_logs(frame, chunks[3], app);
    draw_footer(frame, chunks[4], app);

    if app.confirm_calibration_finish {
        draw_confirm_modal(frame, area, app);
    }
}

fn draw_header(frame: &mut Frame, area: Rect, app: &App, now: Instant) {
    let (link_text, link_style) = match app.link_health(now) {
        LinkHealth::Waiting => (
            "○ WAITING FOR SOMA".to_string(),
            Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
        ),
        LinkHealth::Connected(age) => (
            format!("● LINK {}ms", age.as_millis()),
            Style::default()
                .fg(Color::Green)
                .add_modifier(Modifier::BOLD),
        ),
        LinkHealth::Stale(age) => (
            format!("◐ STALE {:.1}s", age.as_secs_f32()),
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        ),
    };

    let (mode_text, mode_style) = match app.current_mode() {
        None => ("UNKNOWN", Style::default().fg(Color::DarkGray)),
        Some(ControlMode::Idle) => (
            " IDLE ",
            Style::default()
                .fg(Color::Black)
                .bg(Color::Gray)
                .add_modifier(Modifier::BOLD),
        ),
        Some(ControlMode::Control) => (
            " CONTROL ",
            Style::default()
                .fg(Color::Black)
                .bg(Color::Green)
                .add_modifier(Modifier::BOLD),
        ),
        Some(ControlMode::Calibration) => (
            " CALIBRATION ",
            Style::default()
                .fg(Color::Black)
                .bg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        ),
    };

    let (legs_online, arm_online) = app.online_servo_counts();
    let legs_color = if legs_online == LEG_SERVO_COUNT {
        Color::Green
    } else if legs_online == 0 {
        Color::DarkGray
    } else {
        Color::Yellow
    };

    let mut spans = vec![
        Span::styled(
            " TETHER ",
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw("│ "),
        Span::styled(link_text, link_style),
        Span::raw(" │ Mode: "),
        Span::styled(mode_text, mode_style),
        Span::raw(" │ Servos: "),
        Span::styled(
            format!("Legs {legs_online}/12"),
            Style::default().fg(legs_color).add_modifier(Modifier::BOLD),
        ),
        Span::raw(format!("  Arm {arm_online}/3")),
    ];

    if let Some(notice) = &app.last_notice {
        spans.push(Span::raw(" │ "));
        spans.push(Span::styled(
            notice.as_str(),
            Style::default().fg(Color::Magenta),
        ));
    }

    let header = Paragraph::new(Line::from(spans))
        .block(Block::default().borders(Borders::ALL).title("Argos Soma Teleop"));
    frame.render_widget(header, area);
}

fn draw_top_panels(frame: &mut Frame, area: Rect, app: &App) {
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(55), Constraint::Percentage(45)])
        .split(area);

    draw_velocity_panel(frame, cols[0], app);
    draw_calibration_panel(frame, cols[1], app);
}

fn draw_velocity_panel(frame: &mut Frame, area: Rect, app: &App) {
    let in_control = app.is_in_control_mode();
    let border_color = if in_control {
        Color::Green
    } else {
        Color::DarkGray
    };
    let bar_width = area.width.saturating_sub(36).clamp(10, 32) as usize;

    let cmd = app.control_input;
    let tx_line = if in_control {
        Line::from(vec![
            Span::styled(
                "TX: 20 Hz active ",
                Style::default()
                    .fg(Color::Green)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("(sent: {})  [Space/0] Stand", app.control_tx_count),
                Style::default().fg(Color::Gray),
            ),
        ])
    } else {
        Line::from(vec![
            Span::styled("TX: paused ", Style::default().fg(Color::DarkGray)),
            Span::styled(
                "— press [2] to enter Control mode  ([Esc] E-STOP)",
                Style::default().fg(Color::Yellow),
            ),
        ])
    };

    let lines = vec![
        velocity_bar_line(
            "vx  (W/S)",
            cmd.vx,
            VX_LIMITS.1,
            "m/s  ",
            bar_width,
            in_control,
        ),
        velocity_bar_line(
            "vy  (A/D)",
            cmd.vy,
            VY_LIMITS.1,
            "m/s  ",
            bar_width,
            in_control,
        ),
        velocity_bar_line(
            "yaw (Q/E)",
            cmd.yaw,
            YAW_LIMITS.1,
            "rad/s",
            bar_width,
            in_control,
        ),
        Line::from(""),
        tx_line,
        Line::from(Span::styled(
            "Limits: vx ±0.80 (0.05) │ vy ±0.50 (0.05) │ yaw ±2.50 (0.20)",
            Style::default().fg(Color::DarkGray),
        )),
    ];

    let widget = Paragraph::new(lines).block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(border_color))
            .title("Locomotion (soma/control/input)"),
    );
    frame.render_widget(widget, area);
}

fn velocity_bar_line(
    label: &str,
    value: f32,
    max_abs: f32,
    unit: &str,
    width: usize,
    active: bool,
) -> Line<'static> {
    let half = (width / 2).max(4);
    let ratio = (value / max_abs).clamp(-1.0, 1.0);
    let filled = (ratio.abs() * half as f32).round() as usize;

    let left_fill = if ratio < 0.0 { filled.min(half) } else { 0 };
    let right_fill = if ratio > 0.0 { filled.min(half) } else { 0 };

    let left_str = format!("{}{}", "░".repeat(half - left_fill), "█".repeat(left_fill));
    let right_str = format!(
        "{}{}",
        "█".repeat(right_fill),
        "░".repeat(half - right_fill)
    );

    let active_color = if !active {
        Color::DarkGray
    } else if value.abs() < 1e-4 {
        Color::Gray
    } else if value > 0.0 {
        Color::Green
    } else {
        Color::Cyan
    };

    Line::from(vec![
        Span::styled(
            format!("{label:<9} "),
            Style::default().fg(if active { Color::White } else { Color::DarkGray }),
        ),
        Span::styled(
            format!("{value:+6.2} "),
            Style::default()
                .fg(active_color)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(format!("{unit} "), Style::default().fg(Color::DarkGray)),
        Span::styled("[", Style::default().fg(Color::DarkGray)),
        Span::styled(left_str, Style::default().fg(active_color)),
        Span::styled("│", Style::default().fg(Color::White)),
        Span::styled(right_str, Style::default().fg(active_color)),
        Span::styled("]", Style::default().fg(Color::DarkGray)),
    ])
}

fn draw_calibration_panel(frame: &mut Frame, area: Rect, app: &App) {
    let in_cal = app.is_in_calibration_mode();
    let border_color = if in_cal {
        Color::Yellow
    } else {
        Color::DarkGray
    };

    let last_cal_span = match app.soma_state.and_then(|s| s.last_calibration) {
        None => Span::styled("None", Style::default().fg(Color::DarkGray)),
        Some(CalibrationResult::Ok) => Span::styled(
            format_calibration_result(CalibrationResult::Ok),
            Style::default()
                .fg(Color::Green)
                .add_modifier(Modifier::BOLD),
        ),
        Some(err) => Span::styled(
            format_calibration_result(err),
            Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
        ),
    };

    let req_legs_span = if app.require_all_legs_online {
        Span::styled("YES", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD))
    } else {
        Span::styled("NO", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))
    };

    let action_line = if in_cal {
        Line::from(vec![
            Span::styled(
                "[f] Finish & Save Flash  ",
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                "[c] Cancel",
                Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
            ),
        ])
    } else {
        Line::from(Span::styled(
            "Press [3] to enter Calibration mode (torque off)",
            Style::default().fg(Color::Gray),
        ))
    };

    let lines = vec![
        Line::from(vec![
            Span::styled("[p] Pose: ", Style::default().fg(Color::Cyan)),
            Span::styled(
                calibration_pose_label(app.calibration_pose),
                Style::default().fg(Color::White).add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(vec![
            Span::styled("[l] Require all legs online: ", Style::default().fg(Color::Cyan)),
            req_legs_span,
        ]),
        Line::from(vec![
            Span::styled("Last result: ", Style::default().fg(Color::Gray)),
            last_cal_span,
        ]),
        Line::from(""),
        action_line,
        Line::from(Span::styled(
            "Modes: [1] Idle  [2] Control  [3] Calibration  [Esc] E-STOP",
            Style::default().fg(Color::DarkGray),
        )),
    ];

    let widget = Paragraph::new(lines)
        .wrap(Wrap { trim: true })
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(border_color))
                .title("Calibration & Mode (soma/command)"),
        );
    frame.render_widget(widget, area);
}

fn draw_servos(frame: &mut Frame, area: Rect, app: &App, wide: bool) {
    let highlight = app.is_in_calibration_mode();
    if wide {
        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Percentage(35),
                Constraint::Percentage(35),
                Constraint::Percentage(30),
            ])
            .split(area);

        render_servo_table(
            frame,
            cols[0],
            "Front Legs (FL 11-13 / FR 21-23)",
            &[0, 1, 2, 3, 4, 5],
            app.soma_state.as_ref(),
            highlight,
        );
        render_servo_table(
            frame,
            cols[1],
            "Rear Legs (BR 31-33 / BL 41-43)",
            &[6, 7, 8, 9, 10, 11],
            app.soma_state.as_ref(),
            highlight,
        );
        render_servo_table(
            frame,
            cols[2],
            "Arm (51-53)",
            &[12, 13, 14],
            app.soma_state.as_ref(),
            highlight,
        );
    } else {
        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
            .split(area);

        render_servo_table(
            frame,
            cols[0],
            "Front Legs & Arm (FL / FR / ARM)",
            &[0, 1, 2, 3, 4, 5, 12, 13, 14],
            app.soma_state.as_ref(),
            highlight,
        );
        render_servo_table(
            frame,
            cols[1],
            "Rear Legs (BR / BL)",
            &[6, 7, 8, 9, 10, 11],
            app.soma_state.as_ref(),
            highlight,
        );
    }
}

fn render_servo_table(
    frame: &mut Frame,
    area: Rect,
    title: &str,
    slots: &[usize],
    state: Option<&SomaState>,
    highlight_calibration: bool,
) {
    let header = Row::new(["St", "ID", "Joint", "Pos", "Zero", "Angle"]).style(
        Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD),
    );

    let rows: Vec<Row> = slots
        .iter()
        .map(|&slot| {
            let meta = SERVO_META[slot];
            let joint_label = format!("{} {}", meta.group, meta.joint);
            match state {
                Some(st) => {
                    let online = (st.online_mask & (1u16 << slot)) != 0;
                    let (dot, row_style) = if online {
                        (
                            Span::styled("●", Style::default().fg(Color::Green)),
                            if highlight_calibration {
                                Style::default().fg(Color::Yellow)
                            } else {
                                Style::default().fg(Color::White)
                            },
                        )
                    } else {
                        (
                            Span::styled("○", Style::default().fg(Color::Red)),
                            Style::default().fg(Color::DarkGray),
                        )
                    };
                    Row::new([
                        Cell::from(dot),
                        Cell::from(format!("{}", meta.id)),
                        Cell::from(joint_label),
                        Cell::from(format!("{:4}", st.positions[slot])),
                        Cell::from(format!("{:4}", st.zero_positions[slot])),
                        Cell::from(format!("{:+6.1}°", st.angles_deg[slot])),
                    ])
                    .style(row_style)
                }
                None => Row::new([
                    Cell::from(Span::styled("·", Style::default().fg(Color::DarkGray))),
                    Cell::from(format!("{}", meta.id)),
                    Cell::from(joint_label),
                    Cell::from("   —"),
                    Cell::from("   —"),
                    Cell::from("     —"),
                ])
                .style(Style::default().fg(Color::DarkGray)),
            }
        })
        .collect();

    let widths = [
        Constraint::Length(2),
        Constraint::Length(3),
        Constraint::Min(9),
        Constraint::Length(5),
        Constraint::Length(5),
        Constraint::Length(8),
    ];

    let border_style = if highlight_calibration {
        Style::default().fg(Color::Yellow)
    } else {
        Style::default().fg(Color::DarkGray)
    };

    let table = Table::new(rows, widths)
        .header(header)
        .column_spacing(1)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(border_style)
                .title(title),
        );
    frame.render_widget(table, area);
}

fn draw_logs(frame: &mut Frame, area: Rect, app: &App) {
    let visible = app.visible_logs();
    let inner_height = area.height.saturating_sub(2) as usize;
    let total = visible.len();
    let max_scroll = total.saturating_sub(inner_height);
    let scroll_from_bottom = app.log_scroll_from_bottom.min(max_scroll);

    let end = total.saturating_sub(scroll_from_bottom);
    let start = end.saturating_sub(inner_height);

    let lines: Vec<Line> = if total == 0 {
        vec![Line::from(Span::styled(
            "Waiting for logs on soma/log/* ...",
            Style::default().fg(Color::DarkGray),
        ))]
    } else {
        visible[start..end]
            .iter()
            .map(|entry| {
                let (tag, style) = match entry.source {
                    LogSource::Soma(SomaLogLevel::Debug) => {
                        ("DBG", Style::default().fg(Color::DarkGray))
                    }
                    LogSource::Soma(SomaLogLevel::Info) => {
                        ("INF", Style::default().fg(Color::Cyan))
                    }
                    LogSource::Soma(SomaLogLevel::Warn) => (
                        "WRN",
                        Style::default()
                            .fg(Color::Yellow)
                            .add_modifier(Modifier::BOLD),
                    ),
                    LogSource::Soma(SomaLogLevel::Error) => (
                        "ERR",
                        Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
                    ),
                    LogSource::Tether => (
                        "TTR",
                        Style::default()
                            .fg(Color::Magenta)
                            .add_modifier(Modifier::BOLD),
                    ),
                };

                Line::from(vec![
                    Span::styled(
                        format!("{} ", format_elapsed(entry.elapsed)),
                        Style::default().fg(Color::DarkGray),
                    ),
                    Span::styled(format!("[{tag}] "), style),
                    Span::raw(entry.message.as_str()),
                ])
            })
            .collect()
    };

    let follow_label = if scroll_from_bottom == 0 {
        "FOLLOW".to_string()
    } else {
        format!("SCROLL +{scroll_from_bottom} (End: follow)")
    };
    let debug_label = if app.show_debug_logs { "ON" } else { "OFF" };
    let title = format!(
        "Soma Logs (soma/log/*) [v: DBG {debug_label}] [{follow_label}] [Ctrl+L: Clear]"
    );

    let logs_widget = Paragraph::new(lines).block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::DarkGray))
            .title(title),
    );
    frame.render_widget(logs_widget, area);
}

fn draw_footer(frame: &mut Frame, area: Rect, app: &App) {
    let text = if app.confirm_calibration_finish {
        " CONFIRM FLASH WRITE: [Y/Enter] Write Calibration to Flash  │  [N/Esc] Cancel  │  [Ctrl+Q] Quit"
    } else {
        " [1]Idle [2]Control [3]Calib [Esc]E-STOP │ [W/S]vx [A/D]vy [Q/E]yaw [Space/0]Stand │ [p]Pose [l]Legs [f]Save [c]Cancel │ [v]Dbg [↑↓]Log [Ctrl+Q]Quit"
    };

    let footer = Paragraph::new(text).style(Style::default().fg(Color::Black).bg(Color::Gray));
    frame.render_widget(footer, area);
}

fn draw_confirm_modal(frame: &mut Frame, area: Rect, app: &App) {
    let popup = centered_rect(64, 11, area);
    frame.render_widget(Clear, popup);

    let (legs_online, arm_online) = app.online_servo_counts();
    let warning = if app.require_all_legs_online && legs_online < LEG_SERVO_COUNT {
        Span::styled(
            format!(
                "Warning: only {legs_online}/12 leg servos online — soma will reject Finish!"
            ),
            Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
        )
    } else {
        Span::styled(
            format!("Online servos: Legs {legs_online}/12, Arm {arm_online}/3"),
            Style::default().fg(Color::Green),
        )
    };

    let lines = vec![
        Line::from(Span::styled(
            "Capture live servo positions and write to ESP32 flash (0x330000)?",
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(vec![
            Span::raw("Pose: "),
            Span::styled(
                calibration_pose_label(app.calibration_pose),
                Style::default().fg(Color::White).add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(vec![
            Span::raw("Require all legs online: "),
            Span::styled(
                if app.require_all_legs_online {
                    "YES"
                } else {
                    "NO"
                },
                Style::default().fg(Color::White).add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(warning),
        Line::from(""),
        Line::from(vec![
            Span::styled(
                " [Y / Enter] Confirm & Save ",
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::Green)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw("    "),
            Span::styled(
                " [N / Esc] Cancel ",
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::Red)
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
    ];

    let modal = Paragraph::new(lines)
        .alignment(Alignment::Center)
        .wrap(Wrap { trim: true })
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(
                    Style::default()
                        .fg(Color::Yellow)
                        .add_modifier(Modifier::BOLD),
                )
                .title(" Confirm Flash Calibration "),
        );
    frame.render_widget(modal, popup);
}

fn centered_rect(width: u16, height: u16, area: Rect) -> Rect {
    let popup_w = width.min(area.width.saturating_sub(2)).max(1);
    let popup_h = height.min(area.height.saturating_sub(2)).max(1);
    let x = area.x + area.width.saturating_sub(popup_w) / 2;
    let y = area.y + area.height.saturating_sub(popup_h) / 2;
    Rect::new(x, y, popup_w, popup_h)
}

fn format_elapsed(d: Duration) -> String {
    let total_secs = d.as_secs();
    let mins = total_secs / 60;
    let secs = total_secs % 60;
    let tenths = d.subsec_millis() / 100;
    format!("+{mins:02}:{secs:02}.{tenths}")
}
