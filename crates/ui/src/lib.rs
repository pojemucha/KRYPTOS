slint::include_modules!();

use chrono::{Duration, Local};
use kryptos_net::{NetEvent, spawn_mdns_scanner};
use rusqlite::Connection;
use slint::{FilterModel, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

type Histories = Rc<RefCell<HashMap<String, Rc<VecModel<MessageData>>>>>;

enum UiEvent {
    LanChanged,
    MessageReceived { from: String, text: String },
}

// ─────────────────────────── SQLite ───────────────────────────

fn init_db() -> Connection {
    let conn = Connection::open("kryptos_lan.db").expect("db");
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS trusted_networks (
            peer_id TEXT PRIMARY KEY,
            trusted INTEGER NOT NULL DEFAULT 0
        );",
    )
    .ok();
    conn
}

fn is_trusted(conn: &Connection, peer_id: &str) -> bool {
    conn.query_row(
        "SELECT trusted FROM trusted_networks WHERE peer_id = ?1",
        [peer_id],
        |row| row.get::<_, i32>(0),
    )
    .unwrap_or(0)
        == 1
}

fn set_trusted(conn: &Connection, peer_id: &str, trusted: bool) {
    conn.execute(
        "INSERT OR REPLACE INTO trusted_networks (peer_id, trusted) VALUES (?1, ?2)",
        rusqlite::params![peer_id, if trusted { 1 } else { 0 }],
    )
    .ok();
}

// ─────────────────────────── Темы ───────────────────────────

#[derive(Clone)]
struct Theme {
    c1: slint::Color,
    c2: slint::Color,
    c3: slint::Color,
    c4: slint::Color,
    c5: slint::Color,
}

fn color_to_hex(c: slint::Color) -> String {
    format!("#{:02X}{:02X}{:02X}", c.red(), c.green(), c.blue())
}

fn theme_to_data(t: &Theme) -> ThemeData {
    ThemeData {
        c1: t.c1,
        c2: t.c2,
        c3: t.c3,
        c4: t.c4,
        c5: t.c5,
    }
}

fn themes_to_model(list: &[Theme]) -> ModelRc<ThemeData> {
    let data: Vec<ThemeData> = list.iter().map(theme_to_data).collect();
    ModelRc::from(Rc::new(VecModel::from(data)))
}

fn default_themes() -> Vec<Theme> {
    vec![
        Theme {
            c1: slint::Color::from_rgb_u8(0xFF, 0x5C, 0xA8),
            c2: slint::Color::from_rgb_u8(0x00, 0xF0, 0xFF),
            c3: slint::Color::from_rgb_u8(0xBC, 0x6F, 0xFF),
            c4: slint::Color::from_rgb_u8(0xFF, 0xB8, 0x6B),
            c5: slint::Color::from_rgb_u8(0x0B, 0x0F, 0x2B),
        },
        Theme {
            c1: slint::Color::from_rgb_u8(0xFE, 0x2E, 0x4B),
            c2: slint::Color::from_rgb_u8(0x0F, 0x0E, 0x0E),
            c3: slint::Color::from_rgb_u8(0x16, 0x13, 0x16),
            c4: slint::Color::from_rgb_u8(0x4B, 0x4A, 0x4B),
            c5: slint::Color::from_rgb_u8(0xFF, 0xFF, 0xFF),
        },
        Theme {
            c1: slint::Color::from_rgb_u8(0x0B, 0x0F, 0x14),
            c2: slint::Color::from_rgb_u8(0x0B, 0x1A, 0x5C),
            c3: slint::Color::from_rgb_u8(0x2F, 0x5B, 0xFF),
            c4: slint::Color::from_rgb_u8(0xD4, 0xF5, 0x3C),
            c5: slint::Color::from_rgb_u8(0xFF, 0xFF, 0xFF),
        },
        Theme {
            c1: slint::Color::from_rgb_u8(0x03, 0xD2, 0x6F),
            c2: slint::Color::from_rgb_u8(0x01, 0x46, 0x51),
            c3: slint::Color::from_rgb_u8(0xEA, 0xF4, 0xF4),
            c4: slint::Color::from_rgb_u8(0xCE, 0xF4, 0x31),
            c5: slint::Color::from_rgb_u8(0x16, 0x15, 0x14),
        },
        Theme {
            c1: slint::Color::from_rgb_u8(0x1F, 0x2A, 0x44),
            c2: slint::Color::from_rgb_u8(0xE1, 0xFF, 0x7C),
            c3: slint::Color::from_rgb_u8(0x4A, 0xD1, 0xB0),
            c4: slint::Color::from_rgb_u8(0xDB, 0xDB, 0xDB),
            c5: slint::Color::from_rgb_u8(0x2E, 0x2E, 0x2E),
        },
    ]
}

fn apply_theme_struct(ui: &KryptosApp, t: &Theme) {
    let p = ui.global::<Palette>();
    p.set_matrix_green(t.c1);
    p.set_matrix_dim(t.c2);
    p.set_matrix_bg(t.c5);
    p.set_matrix_panel(t.c2);
    p.set_matrix_line(t.c2);
    p.set_matrix_text(t.c3);
    p.set_matrix_warn(t.c4);
}

// ─────────────────────────── Утилиты ───────────────────────────

fn qr_image(data: &str) -> slint::Image {
    use qrcode::{Color, QrCode};
    let code = match QrCode::new(data.as_bytes()) {
        Ok(c) => c,
        Err(_) => return slint::Image::default(),
    };
    let w = code.width();
    let colors = code.to_colors();
    let scale = 6usize;
    let quiet = 4usize;
    let dim = (w + quiet * 2) * scale;
    let mut buf = SharedPixelBuffer::<Rgba8Pixel>::new(dim as u32, dim as u32);
    let px = buf.make_mut_slice();
    for p in px.iter_mut() {
        *p = Rgba8Pixel {
            r: 255,
            g: 255,
            b: 255,
            a: 255,
        };
    }
    let dark = Rgba8Pixel {
        r: 10,
        g: 14,
        b: 26,
        a: 255,
    };
    for y in 0..w {
        for x in 0..w {
            if colors[y * w + x] == Color::Dark {
                let ox = (quiet + x) * scale;
                let oy = (quiet + y) * scale;
                for dy in 0..scale {
                    for dx in 0..scale {
                        px[(oy + dy) * dim + (ox + dx)] = dark;
                    }
                }
            }
        }
    }
    slint::Image::from_rgba8(buf)
}

fn random_color() -> slint::Color {
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos() as u32;
    slint::Color::from_rgb_u8(
        (seed & 0x7F) as u8 + 64,
        ((seed >> 8) & 0x7F) as u8 + 64,
        ((seed >> 16) & 0x7F) as u8 + 64,
    )
}

fn first_letter(name: &str) -> String {
    name.chars()
        .next()
        .map(|c| c.to_string())
        .unwrap_or_else(|| "?".to_string())
}

fn parse_hex(s: &str) -> Option<slint::Color> {
    let s = s.trim().trim_start_matches('#');
    if s.len() != 6 {
        return None;
    }
    Some(slint::Color::from_rgb_u8(
        u8::from_str_radix(&s[0..2], 16).ok()?,
        u8::from_str_radix(&s[2..4], 16).ok()?,
        u8::from_str_radix(&s[4..6], 16).ok()?,
    ))
}

fn format_message_time_at(
    dt: chrono::DateTime<Local>,
    now: chrono::DateTime<Local>,
    use_timestamp: bool,
) -> String {
    if use_timestamp {
        return dt.timestamp().to_string();
    }
    if dt.date_naive() == now.date_naive() {
        dt.format("%H:%M").to_string()
    } else {
        dt.format("%d.%m %H:%M").to_string()
    }
}

fn make_message_at(
    text: &str,
    outgoing: bool,
    sender: &str,
    is_group: bool,
    dt: chrono::DateTime<Local>,
    use_timestamp: bool,
) -> MessageData {
    MessageData {
        text: text.into(),
        outgoing,
        display_date: format_message_time_at(dt, Local::now(), use_timestamp).into(),
        sender: sender.into(),
        is_group,
    }
}

fn make_message(
    text: &str,
    outgoing: bool,
    sender: &str,
    is_group: bool,
    use_timestamp: bool,
) -> MessageData {
    make_message_at(
        text,
        outgoing,
        sender,
        is_group,
        Local::now(),
        use_timestamp,
    )
}

fn networks_to_model(list: &[LanNetwork]) -> ModelRc<LanNetwork> {
    ModelRc::from(Rc::new(VecModel::from(list.to_vec())))
}

fn add_system_message(
    ui: &KryptosApp,
    histories: &Histories,
    chats: &Rc<VecModel<ChatData>>,
    placeholder: &str,
) {
    let active = ui.get_active_chat();
    let filtered = ui.get_chats();
    if active < 0 || (active as usize) >= filtered.row_count() {
        return;
    }
    let chat = filtered.row_data(active as usize).unwrap();
    let name = chat.name.to_string();
    let is_group = chat.is_group;
    let use_ts = ui.get_use_timestamp();

    let history = {
        let mut map = histories.borrow_mut();
        map.entry(name.clone())
            .or_insert_with(|| Rc::new(VecModel::default()))
            .clone()
    };
    let mut msgs: Vec<MessageData> = history.iter().collect();
    msgs.push(make_message(
        placeholder,
        true,
        &ui.get_my_name(),
        is_group,
        use_ts,
    ));
    history.set_vec(msgs);

    ui.set_last_message_index(history.row_count() as i32 - 1);
    ui.invoke_scroll_to_bottom();

    let mut all: Vec<ChatData> = chats.iter().collect();
    if let Some(pos) = all.iter().position(|c| c.name == name) {
        let mut updated = all[pos].clone();
        updated.last_message = placeholder.into();
        updated.time = Local::now().format("%H:%M").to_string().into();
        all.remove(pos);
        all.insert(0, updated);
        chats.set_vec(all);
    }
}

// ─────────────────────────── run ───────────────────────────
#[rustfmt::skip]
pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let ui = KryptosApp::new()?;

    // ── темы ──
    let themes = Rc::new(RefCell::new(default_themes()));
    {
        let list = themes.borrow();
        apply_theme_struct(&ui, &list[3]);
        ui.set_theme_list(themes_to_model(&list));
    }
    ui.global::<Palette>().set_theme_index(3);

    // ── профиль ──
    ui.set_my_name("anon".into());
    ui.set_my_avatar_letter("K".into());
    ui.set_my_avatar_color(random_color());
    ui.set_use_timestamp(false);
    ui.set_dht_enabled(true);
    ui.set_lan_enabled(false);
    ui.set_allow_nickname_discovery(true);

    // ── LAN ──
    let lan_networks: Arc<Mutex<Vec<LanNetwork>>> = Arc::new(Mutex::new(Vec::new()));
    ui.set_lan_networks(networks_to_model(&[]));

    // ── чаты и истории ──
    let chats_original = Rc::new(VecModel::from(vec![
        ChatData {
            name: "Алиса".into(),
            last_message: "Скинь ключ, плиз 🔑".into(),
            time: "12:40".into(),
            unread: 2,
            avatar_letter: "А".into(),
            avatar_color: slint::Color::from_rgb_u8(0xE1, 0x70, 0x55),
            is_group: false,
            members: ModelRc::default(),
            is_admin: false,
            avatar_image: slint::Image::default(),
            peer_id: "".into(),
        },
        ChatData {
            name: "Борис".into(),
            last_message: "Готово, зашифровал".into(),
            time: "11:15".into(),
            unread: 0,
            avatar_letter: "Б".into(),
            avatar_color: slint::Color::from_rgb_u8(0x6C, 0x9B, 0xD8),
            is_group: false,
            members: ModelRc::default(),
            is_admin: false,
            avatar_image: slint::Image::default(),
            peer_id: "".into(),
        },
        ChatData {
            name: "Kryptos Group".into(),
            last_message: "Новый peer подключился".into(),
            time: "вчера".into(),
            unread: 5,
            avatar_letter: "K".into(),
            avatar_color: slint::Color::from_rgb_u8(0x00, 0xB8, 0x84),
            is_group: true,
            members: ModelRc::from(Rc::new(VecModel::from(vec![
                SharedString::from("Вы"),
                SharedString::from("Алиса"),
                SharedString::from("Борис"),
            ]))),
            is_admin: true,
            avatar_image: slint::Image::default(),
            peer_id: "".into(),
        },
    ]));

    let chats_filtered = Rc::new(FilterModel::new(chats_original.clone(), |_| true));
    ui.set_chats(slint::ModelRc::new(chats_filtered));

    let _yesterday = Local::now() - Duration::days(1);
    let two_days_ago = Local::now() - Duration::days(2);
    let use_ts = false;
    let mut histories_map: HashMap<String, Rc<VecModel<MessageData>>> = HashMap::new();
    histories_map.insert(
        "Алиса".into(),
        Rc::new(VecModel::from(vec![
            make_message_at("Это было два дня назад", false, "Алиса", false, two_days_ago, use_ts),
            make_message("Привет 👋", false, "Алиса", false, use_ts),
        ])),
    );
    histories_map.insert(
        "Борис".into(),
        Rc::new(VecModel::from(vec![
            make_message("Слушай, зашифровал файл", true, "Вы", false, use_ts),
            make_message("Готово, зашифровал", false, "Борис", false, use_ts),
        ])),
    );
    histories_map.insert(
        "Kryptos Group".into(),
        Rc::new(VecModel::from(vec![
            make_message("Всем привет", false, "Алиса", true, use_ts),
            make_message("Новый peer подключился", false, "Система", true, use_ts),
        ])),
    );
    let histories: Histories = Rc::new(RefCell::new(histories_map));

    // ── канал событий UI ──
    let (ui_tx, ui_rx) = std::sync::mpsc::channel::<UiEvent>();

    // ── mDNS + request_response ──
    let (mut rx, net_handle) = spawn_mdns_scanner();
    let net_handle = Arc::new(net_handle);

    let lan_for_mdns = lan_networks.clone();
    let tx_for_thread = ui_tx.clone();

    std::thread::spawn(move || {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async move {
            let conn = init_db();
            while let Some(event) = rx.recv().await {
                match event {
                    NetEvent::PeerDiscovered { peer_id, addr } => {
                        let trusted = is_trusted(&conn, &peer_id);
                        let mut list = lan_for_mdns.lock().unwrap();
                        if !list.iter().any(|n| n.peer_id == peer_id.as_str()) {
                            list.push(LanNetwork {
                                peer_id: peer_id.clone().into(),
                                ssid: format!("Peer-{}", &peer_id[..8.min(peer_id.len())]).into(),
                                ip: addr.into(),
                                trusted,
                            });
                        }
                        drop(list);
                        let _ = tx_for_thread.send(UiEvent::LanChanged);
                    }
                    NetEvent::PeerExpired { peer_id } => {
                        let mut list = lan_for_mdns.lock().unwrap();
                        list.retain(|n| n.peer_id.as_str() != peer_id.as_str());
                        drop(list);
                        let _ = tx_for_thread.send(UiEvent::LanChanged);
                    }
                    NetEvent::MessageReceived { from, text } => {
                        let _ = tx_for_thread.send(UiEvent::MessageReceived { from, text });
                    }
                }
            }
        });
    });

    // ── UI-таймер: опрашивает канал ──
    let ui_weak_timer = ui.as_weak();
    let chats_timer = chats_original.clone();
    let histories_timer = histories.clone();
    let lan_timer = lan_networks.clone();
    let timer = slint::Timer::default();
    timer.start(
        slint::TimerMode::Repeated,
        std::time::Duration::from_millis(100),
        move || {
            while let Ok(event) = ui_rx.try_recv() {
                if let Some(ui) = ui_weak_timer.upgrade() {
                    match event {
                        UiEvent::LanChanged => {
                            let data: Vec<LanNetwork> = lan_timer.lock().unwrap().clone();
                            ui.set_lan_networks(ModelRc::from(Rc::new(VecModel::from(data))));
                        }
                        UiEvent::MessageReceived { from, text } => {
                            let mut all: Vec<ChatData> = chats_timer.iter().collect();
                            let pos = all.iter().position(|c| c.peer_id.as_str() == from.as_str());
                            let idx = match pos {
                                Some(i) => i,
                                None => {
                                    let name = format!("Peer-{}", &from[..8.min(from.len())]);
                                    all.insert(
                                        0,
                                        ChatData {
                                            name: name.clone().into(),
                                            last_message: "".into(),
                                            time: "".into(),
                                            unread: 0,
                                            avatar_letter: first_letter(&name).into(),
                                            avatar_color: random_color(),
                                            is_group: false,
                                            members: ModelRc::default(),
                                            is_admin: false,
                                            avatar_image: slint::Image::default(),
                                            peer_id: from.clone().into(),
                                        },
                                    );
                                    0
                                }
                            };
                            let name = all[idx].name.to_string();
                            let history = {
                                let mut map = histories_timer.borrow_mut();
                                map.entry(name.clone())
                                    .or_insert_with(|| Rc::new(VecModel::default()))
                                    .clone()
                            };
                            let mut msgs: Vec<MessageData> = history.iter().collect();
                            msgs.push(make_message(&text, false, &from, false, ui.get_use_timestamp()));
                            history.set_vec(msgs);

                            all[idx].last_message = text.into();
                            all[idx].time = Local::now().format("%H:%M").to_string().into();
                            if ui.get_active_chat() != idx as i32 {
                                all[idx].unread += 1;
                            }
                            chats_timer.set_vec(all);

                            if ui.get_active_chat() == idx as i32 {
                                ui.set_messages(history.clone().into());
                                ui.set_last_message_index(history.row_count() as i32 - 1);
                                ui.invoke_scroll_to_bottom();
                            }
                        }
                    }
                }
            }
        },
    );

    // ── поиск ──
    let ui_weak = ui.as_weak();
    let chats_for_search = chats_original.clone();
    ui.on_search_changed(move |query| {
        if let Some(ui) = ui_weak.upgrade() {
            let q = query.to_lowercase();
            let filtered = FilterModel::new(chats_for_search.clone(), move |chat| {
                if q.is_empty() {
                    return true;
                }
                chat.name.to_lowercase().contains(&q) || chat.last_message.to_lowercase().contains(&q)
            });
            ui.set_chats(slint::ModelRc::new(filtered));
        }
    });

    // ── темы ──
    let ui_weak = ui.as_weak();
    let themes_clone = themes.clone();
    ui.on_theme_changed(move |index| {
        if let Some(ui) = ui_weak.upgrade() {
            let list = themes_clone.borrow();
            if index >= 0 && (index as usize) < list.len() {
                apply_theme_struct(&ui, &list[index as usize]);
                ui.global::<Palette>().set_theme_index(index);
            }
        }
    });

    let ui_weak = ui.as_weak();
    let themes_clone = themes.clone();
    ui.on_open_theme_editor(move |index| {
        if let Some(ui) = ui_weak.upgrade() {
            let list = themes_clone.borrow();
            if index >= 0 && (index as usize) < list.len() {
                let t = &list[index as usize];
                ui.set_te_c1(t.c1);
                ui.set_te_c2(t.c2);
                ui.set_te_c3(t.c3);
                ui.set_te_c4(t.c4);
                ui.set_te_c5(t.c5);
                ui.set_te_c1_hex(color_to_hex(t.c1).into());
                ui.set_te_c2_hex(color_to_hex(t.c2).into());
                ui.set_te_c3_hex(color_to_hex(t.c3).into());
                ui.set_te_c4_hex(color_to_hex(t.c4).into());
                ui.set_te_c5_hex(color_to_hex(t.c5).into());
                ui.set_theme_editor_index(index);
                ui.set_theme_editor_is_new(false);
            } else {
                let c1 = slint::Color::from_rgb_u8(0xFF, 0x5C, 0xA8);
                let c2 = slint::Color::from_rgb_u8(0x00, 0xF0, 0xFF);
                let c3 = slint::Color::from_rgb_u8(0xBC, 0x6F, 0xFF);
                let c4 = slint::Color::from_rgb_u8(0xFF, 0xB8, 0x6B);
                let c5 = slint::Color::from_rgb_u8(0x0B, 0x0F, 0x2B);
                ui.set_te_c1(c1);
                ui.set_te_c2(c2);
                ui.set_te_c3(c3);
                ui.set_te_c4(c4);
                ui.set_te_c5(c5);
                ui.set_te_c1_hex(color_to_hex(c1).into());
                ui.set_te_c2_hex(color_to_hex(c2).into());
                ui.set_te_c3_hex(color_to_hex(c3).into());
                ui.set_te_c4_hex(color_to_hex(c4).into());
                ui.set_te_c5_hex(color_to_hex(c5).into());
                ui.set_theme_editor_index(-1);
                ui.set_theme_editor_is_new(true);
            }
            ui.set_theme_editor_open(true);
        }
    });

    let ui_weak = ui.as_weak();
    ui.on_hex_changed(move |slot, hex| {
        if let Some(ui) = ui_weak.upgrade()
            && let Some(color) = parse_hex(&hex) {
                match slot {
                    0 => {
                        ui.set_te_c1(color);
                        ui.set_te_c1_hex(hex);
                    }
                    1 => {
                        ui.set_te_c2(color);
                        ui.set_te_c2_hex(hex);
                    }
                    2 => {
                        ui.set_te_c3(color);
                        ui.set_te_c3_hex(hex);
                    }
                    3 => {
                        ui.set_te_c4(color);
                        ui.set_te_c4_hex(hex);
                    }
                    4 => {
                        ui.set_te_c5(color);
                        ui.set_te_c5_hex(hex);
                    }
                    _ => {}
                }
            }
    });

    let ui_weak = ui.as_weak();
    let themes_clone = themes.clone();
    ui.on_save_theme(move |index, c1, c2, c3, c4, c5| {
        if let Some(ui) = ui_weak.upgrade() {
            let mut list = themes_clone.borrow_mut();
            let new_theme = Theme { c1, c2, c3, c4, c5 };
            if index >= 0 && (index as usize) < list.len() {
                list[index as usize] = new_theme.clone();
            } else {
                list.push(new_theme.clone());
            }
            let idx = if index >= 0 { index as usize } else { list.len() - 1 };
            apply_theme_struct(&ui, &new_theme);
            ui.global::<Palette>().set_theme_index(idx as i32);
            ui.set_theme_list(themes_to_model(&list));
            ui.set_theme_editor_open(false);
        }
    });

    let ui_weak = ui.as_weak();
    let themes_clone = themes.clone();
    ui.on_delete_theme(move |index| {
        if let Some(ui) = ui_weak.upgrade() {
            let mut list = themes_clone.borrow_mut();
            if index >= 0 && (index as usize) < list.len() && list.len() > 1 {
                list.remove(index as usize);
                let t = list[0].clone();
                apply_theme_struct(&ui, &t);
                ui.global::<Palette>().set_theme_index(0);
                ui.set_theme_list(themes_to_model(&list));
            }
            ui.set_theme_editor_open(false);
        }
    });

    let ui_weak = ui.as_weak();
    ui.on_close_theme_editor(move || {
        if let Some(ui) = ui_weak.upgrade() {
            ui.set_theme_editor_open(false);
        }
    });

    // ── QR ──
    let peer_id = "kryptos://peer/12D3KooWQ8f3nJ9xL2mP4vR7tY1cB6hD5aE0sF";
    ui.set_peer_id(peer_id.into());
    ui.set_qr_code(qr_image(peer_id));

    // ── профиль ──
    let ui_weak = ui.as_weak();
    ui.on_open_profile(move || {
        if let Some(ui) = ui_weak.upgrade() {
            ui.set_app_state("profile".into());
        }
    });
    let ui_weak = ui.as_weak();
    ui.on_back_from_profile(move || {
        if let Some(ui) = ui_weak.upgrade() {
            ui.set_app_state("ready".into());
        }
    });
    let ui_weak = ui.as_weak();
    ui.on_save_profile(move |name, _letter| {
        if let Some(ui) = ui_weak.upgrade() {
            ui.set_my_name(name.clone());
            ui.set_my_avatar_letter(first_letter(&name).into());
            ui.set_my_avatar_color(random_color());
            ui.set_app_state("ready".into());
        }
    });

    let ui_weak = ui.as_weak();
    ui.on_pick_avatar(move || {
        if let Some(ui) = ui_weak.upgrade()
            && let Some(path) = rfd::FileDialog::new()
                .add_filter("Images", &["png", "jpg", "jpeg", "webp"])
                .pick_file()
                && let Ok(img) = slint::Image::load_from_path(&path) {
                    ui.set_my_avatar_image(img);
                }
    });

    // ── открытие чата ──
    let ui_weak = ui.as_weak();
    let chats_clone = chats_original.clone();
    let histories_clone = histories.clone();
    ui.on_open_chat(move |index| {
        if let Some(ui) = ui_weak.upgrade() {
            let filtered = ui.get_chats();
            if index >= 0 && (index as usize) < filtered.row_count()
                && let Some(chat) = filtered.row_data(index as usize) {
                    let name = chat.name.to_string();
                    for i in 0..chats_clone.row_count() {
                        if let Some(mut c) = chats_clone.row_data(i)
                            && c.name == name {
                                c.unread = 0;
                                chats_clone.set_row_data(i, c);
                                break;
                            }
                    }
                    if let Some(history) = histories_clone.borrow().get(&name) {
                        ui.set_messages(history.clone().into());
                        ui.set_last_message_index(history.row_count() as i32 - 1);
                        ui.invoke_scroll_to_bottom();
                    } else {
                        ui.set_messages(Rc::new(VecModel::default()).into());
                    }
                    ui.set_active_chat(index);
                    ui.set_chat_title(name.into());
                    ui.set_chat_avatar_letter(chat.avatar_letter.clone());
                    ui.set_chat_avatar_color(chat.avatar_color);
                    ui.set_chat_subtitle(
                        if chat.is_group {
                            format!("{} участников", chat.members.row_count()).into()
                        } else {
                            "в сети".into()
                        },
                    );
                    ui.set_chat_is_group(chat.is_group);
                    ui.set_chat_is_admin(chat.is_admin);
                    ui.set_chat_members(chat.members.clone());
                }
        }
    });

    let ui_weak = ui.as_weak();
    ui.on_back_to_list(move || {
        if let Some(ui) = ui_weak.upgrade() {
            ui.set_active_chat(-1);
        }
    });

    // ── настройки ──
    let ui_weak = ui.as_weak();
    ui.on_open_settings(move || {
        if let Some(ui) = ui_weak.upgrade() {
            ui.set_app_state("settings".into());
        }
    });
    let ui_weak = ui.as_weak();
    ui.on_back_from_settings(move || {
        if let Some(ui) = ui_weak.upgrade() {
            ui.set_app_state("ready".into());
        }
    });

    // ── переключатели ──
    let ui_weak = ui.as_weak();
    ui.on_toggle_timestamp(move |v| {
        if let Some(ui) = ui_weak.upgrade() {
            ui.set_use_timestamp(v);
        }
    });
    let ui_weak = ui.as_weak();
    ui.on_toggle_dht(move |v| {
        if let Some(ui) = ui_weak.upgrade() {
            ui.set_dht_enabled(v);
        }
    });
    let ui_weak = ui.as_weak();
    let lan_clone = lan_networks.clone();
    ui.on_toggle_lan(move |v| {
        if let Some(ui) = ui_weak.upgrade() {
            ui.set_lan_enabled(v);
            if !v {
                lan_clone.lock().unwrap().clear();
                ui.set_lan_networks(networks_to_model(&[]));
            }
        }
    });
    let ui_weak = ui.as_weak();
    ui.on_toggle_nickname(move |v| {
        if let Some(ui) = ui_weak.upgrade() {
            ui.set_allow_nickname_discovery(v);
        }
    });

    // ── LAN: обновить / одобрить / блокировать ──
    let ui_weak = ui.as_weak();
    ui.on_refresh_lan(move || {
        if let Some(ui) = ui_weak.upgrade() {
            ui.set_lan_networks(networks_to_model(&[]));
        }
    });

    let ui_weak = ui.as_weak();
    let lan_clone = lan_networks.clone();
    ui.on_approve_network(move |idx| {
        if let Some(ui) = ui_weak.upgrade() {
            let mut list = lan_clone.lock().unwrap();
            if idx >= 0 && (idx as usize) < list.len() {
                list[idx as usize].trusted = true;
                let conn = init_db();
                set_trusted(&conn, list[idx as usize].peer_id.as_str(), true);
                ui.set_lan_networks(networks_to_model(&list));
            }
        }
    });

    let ui_weak = ui.as_weak();
    let lan_clone = lan_networks.clone();
    ui.on_block_network(move |idx| {
        if let Some(ui) = ui_weak.upgrade() {
            let mut list = lan_clone.lock().unwrap();
            if idx >= 0 && (idx as usize) < list.len() {
                let pid = list[idx as usize].peer_id.clone();
                list.remove(idx as usize);
                let conn = init_db();
                set_trusted(&conn, pid.as_str(), false);
                ui.set_lan_networks(networks_to_model(&list));
            }
        }
    });

    // ── QR ──
    let ui_weak = ui.as_weak();
    ui.on_open_qr(move || {
        if let Some(ui) = ui_weak.upgrade() {
            ui.set_app_state("qr".into());
        }
    });
    let ui_weak = ui.as_weak();
    ui.on_back_from_qr(move || {
        if let Some(ui) = ui_weak.upgrade() {
            ui.set_app_state("ready".into());
        }
    });

    // ── переименование ──
    let ui_weak = ui.as_weak();
    let chats_clone = chats_original.clone();
    let histories_clone = histories.clone();
    ui.on_save_peer(move |old_name, new_name, _letter| {
        if let Some(ui) = ui_weak.upgrade() {
            for i in 0..chats_clone.row_count() {
                if let Some(mut c) = chats_clone.row_data(i)
                    && c.name == old_name {
                        c.name = new_name.clone();
                        c.avatar_letter = first_letter(&new_name).into();
                        chats_clone.set_row_data(i, c);
                        break;
                    }
            }
            let mut map = histories_clone.borrow_mut();
            if let Some(hist) = map.remove(&old_name.to_string()) {
                map.insert(new_name.to_string(), hist);
            }
            ui.set_chat_title(new_name);
        }
    });

    // ── вложения ──
    let ui_weak = ui.as_weak();
    let h = histories.clone();
    let c = chats_original.clone();
    ui.on_attach_photo(move || {
        if let Some(ui) = ui_weak.upgrade() {
            add_system_message(&ui, &h, &c, "[фото]");
        }
    });
    let ui_weak = ui.as_weak();
    let h = histories.clone();
    let c = chats_original.clone();
    ui.on_attach_file(move || {
        if let Some(ui) = ui_weak.upgrade() {
            add_system_message(&ui, &h, &c, "[файл]");
        }
    });
    let ui_weak = ui.as_weak();
    let h = histories.clone();
    let c = chats_original.clone();
    ui.on_attach_media(move || {
        if let Some(ui) = ui_weak.upgrade() {
            add_system_message(&ui, &h, &c, "[медиа]");
        }
    });

    // ── отправка ──
    let ui_weak = ui.as_weak();
    let histories_clone = histories.clone();
    let chats_clone = chats_original.clone();
    let net_handle_clone = net_handle.clone();
    ui.on_send(move || {
        let ui = ui_weak.unwrap();
        let text = ui.get_input_text().to_string();
        if text.trim().is_empty() {
            return;
        }
        let active = ui.get_active_chat();
        let filtered = ui.get_chats();
        if active < 0 || (active as usize) >= filtered.row_count() {
            return;
        }
        let chat = filtered.row_data(active as usize).unwrap();
        let name = chat.name.to_string();
        let peer_id = chat.peer_id.to_string();
        let is_group = chat.is_group;
        let use_ts = ui.get_use_timestamp();

        let history = {
            let mut map = histories_clone.borrow_mut();
            map.entry(name.clone())
                .or_insert_with(|| Rc::new(VecModel::default()))
                .clone()
        };
        let mut msgs: Vec<MessageData> = history.iter().collect();
        msgs.push(make_message(&text, true, &ui.get_my_name(), is_group, use_ts));
        history.set_vec(msgs);

        ui.set_last_message_index(history.row_count() as i32 - 1);
        ui.invoke_scroll_to_bottom();

        // отправка по LAN — по peer_id
        if !peer_id.is_empty()
            && let Ok(pid) = peer_id.parse::<kryptos_net::PeerId>() {
                let tx = net_handle_clone.tx_send.clone();
                let txt = text.clone();
                std::thread::spawn(move || {
                    let rt = tokio::runtime::Runtime::new().unwrap();
                    rt.block_on(async move {
                        tx.send((pid, txt)).await.ok();
                    });
                });
            }

        let mut all: Vec<ChatData> = chats_clone.iter().collect();
        if let Some(pos) = all.iter().position(|c| c.name == name) {
            let mut updated = all[pos].clone();
            updated.last_message = text.into();
            updated.time = Local::now().format("%H:%M").to_string().into();
            updated.unread = 0;
            all.remove(pos);
            all.insert(0, updated);
            chats_clone.set_vec(all);
        }

        let q = ui.get_search_query().to_lowercase();
        let filtered_new = FilterModel::new(chats_clone.clone(), move |chat| {
            if q.is_empty() {
                return true;
            }
            chat.name.to_lowercase().contains(&q) || chat.last_message.to_lowercase().contains(&q)
        });
        ui.set_chats(slint::ModelRc::new(filtered_new));
        ui.set_active_chat(0);
        ui.set_input_text("".into());
    });

    // ── создание группы ──
    let ui_weak = ui.as_weak();
    let chats_clone = chats_original.clone();
    ui.on_create_group(move |name| {
        if let Some(ui) = ui_weak.upgrade() {
            let new_chat = ChatData {
                name: name.clone(),
                last_message: "Группа создана".into(),
                time: "сейчас".into(),
                unread: 0,
                avatar_letter: first_letter(&name).into(),
                avatar_color: random_color(),
                is_group: true,
                members: ModelRc::from(Rc::new(VecModel::from(vec![SharedString::from("Вы")]))),
                is_admin: true,
                avatar_image: slint::Image::default(),
                peer_id: "".into(),
            };
            let mut all: Vec<ChatData> = chats_clone.iter().collect();
            all.insert(0, new_chat);
            chats_clone.set_vec(all);

            let q = ui.get_search_query().to_lowercase();
            let filtered_new = FilterModel::new(chats_clone.clone(), move |chat| {
                if q.is_empty() {
                    return true;
                }
                chat.name.to_lowercase().contains(&q) || chat.last_message.to_lowercase().contains(&q)
            });
            ui.set_chats(slint::ModelRc::new(filtered_new));
            ui.set_show_new_group(false);
        }
    });

    // ── добавление друга по имени/peer_id ──
    let ui_weak = ui.as_weak();
    let chats_clone = chats_original.clone();
    let lan_clone = lan_networks.clone();
    ui.on_add_friend(move |input| {
        if let Some(ui) = ui_weak.upgrade() {
            let input_s = input.to_string();
            let found = {
                let list = lan_clone.lock().unwrap();
                list.iter()
                    .find(|n| n.peer_id.as_str() == input_s || n.ssid.as_str() == input_s)
                    .map(|n| (n.peer_id.to_string(), n.ssid.to_string()))
            };
            let (peer_id, name) = match found {
                Some((pid, ssid)) => (pid, ssid),
                None => (String::new(), input_s.clone()),
            };

            let new_chat = ChatData {
                name: name.clone().into(),
                last_message: if peer_id.is_empty() {
                    "peer не найден в LAN".into()
                } else {
                    "Начните переписку".into()
                },
                time: "сейчас".into(),
                unread: 0,
                avatar_letter: first_letter(&name).into(),
                avatar_color: random_color(),
                is_group: false,
                members: ModelRc::default(),
                is_admin: false,
                avatar_image: slint::Image::default(),
                peer_id: peer_id.into(),
            };
            let mut all: Vec<ChatData> = chats_clone.iter().collect();
            all.insert(0, new_chat);
            chats_clone.set_vec(all);

            let q = ui.get_search_query().to_lowercase();
            let filtered_new = FilterModel::new(chats_clone.clone(), move |chat| {
                if q.is_empty() {
                    return true;
                }
                chat.name.to_lowercase().contains(&q) || chat.last_message.to_lowercase().contains(&q)
            });
            ui.set_chats(slint::ModelRc::new(filtered_new));
            ui.set_show_add_friend(false);
        }
    });

    // ── удаление участника ──
    let ui_weak = ui.as_weak();
    let chats_clone = chats_original.clone();
    ui.on_remove_member(move |chat_name, member| {
        if let Some(ui) = ui_weak.upgrade() {
            for i in 0..chats_clone.row_count() {
                if let Some(mut c) = chats_clone.row_data(i)
                    && c.name == chat_name && c.is_group && c.is_admin {
                        let mut members: Vec<SharedString> = c.members.iter().collect();
                        members.retain(|m| m.as_str() != member.as_str());
                        c.members = ModelRc::from(Rc::new(VecModel::from(members)));
                        chats_clone.set_row_data(i, c);
                        break;
                    }
            }
            if let Some(chat) = chats_clone.iter().find(|c| c.name == chat_name) {
                ui.set_chat_members(chat.members.clone());
                ui.set_chat_subtitle(format!("{} участников", chat.members.row_count()).into());
            }
        }
    });

    // ── загрузка ──
    let ui_weak = ui.as_weak();
    ui.on_start_boot(move || {
        let ui = ui_weak.unwrap();
        if ui.get_app_state().as_str() != "welcome" {
            return;
        }
        ui.set_app_state("booting".into());
        let ui_weak = ui.as_weak();
        std::thread::spawn(move || {
            let total_steps = 70;
            for i in 0..=total_steps {
                std::thread::sleep(std::time::Duration::from_millis(100));
                let ui = ui_weak.clone();
                slint::invoke_from_event_loop(move || {
                    if let Some(ui) = ui.upgrade() {
                        let progress = i as f32 / total_steps as f32;
                        ui.set_boot_progress(progress);
                        if i == total_steps {
                            ui.set_app_state("ready".into());
                        }
                    }
                })
                .ok();
            }
        });
    });

    ui.run()?;
    Ok(())
}
