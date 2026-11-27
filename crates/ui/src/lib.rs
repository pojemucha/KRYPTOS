slint::include_modules!();

use chrono::{Duration, Local};
use slint::{FilterModel, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer,SharedString, VecModel};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

type Histories = Rc<RefCell<HashMap<String, Rc<VecModel<MessageData>>>>>;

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
        *p = Rgba8Pixel { r: 255, g: 255, b: 255, a: 255 };
    }
    let dark = Rgba8Pixel { r: 10, g: 14, b: 26, a: 255 };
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
    let r = (seed & 0x7F) as u8 + 64;
    let g = ((seed >> 8) & 0x7F) as u8 + 64;
    let b = ((seed >> 16) & 0x7F) as u8 + 64;
    slint::Color::from_rgb_u8(r, g, b)
}

fn first_letter(name: &str) -> String {
    name.chars().next().map(|c| c.to_string()).unwrap_or_else(|| "?".to_string())
}

fn format_message_time_at(
    dt: chrono::DateTime<Local>,
    now: chrono::DateTime<Local>,
    use_timestamp: bool,
) -> String {
    if use_timestamp {
        return dt.timestamp().to_string();
    }
    let today = now.date_naive();
    let msg_date = dt.date_naive();
    if msg_date == today {
        dt.format("%H:%M").to_string()
    } else {
        dt.format("%d.%m %H:%M").to_string()
    }
}

fn format_message_time(dt: chrono::DateTime<Local>, use_timestamp: bool) -> String {
    format_message_time_at(dt, Local::now(), use_timestamp)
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
        display_date: format_message_time(dt, use_timestamp).into(),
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
    make_message_at(text, outgoing, sender, is_group, Local::now(), use_timestamp)
}

fn apply_theme(ui: &KryptosApp, index: i32) {
    let p = ui.global::<Palette>();
    match index {
        0 => {
            p.set_matrix_green(slint::Color::from_rgb_u8(0xFF, 0x5C, 0xA8));
            p.set_matrix_dim(slint::Color::from_rgb_u8(0xBC, 0x6F, 0xFF));
            p.set_matrix_bg(slint::Color::from_rgb_u8(0x0B, 0x0F, 0x2B));
            p.set_matrix_panel(slint::Color::from_rgb_u8(0x15, 0x1A, 0x3D));
            p.set_matrix_line(slint::Color::from_rgb_u8(0x2A, 0x30, 0x5A));
            p.set_matrix_text(slint::Color::from_rgb_u8(0x00, 0xF0, 0xFF));
            p.set_matrix_warn(slint::Color::from_rgb_u8(0xFF, 0xB8, 0x6B));
        }
        1 => {
            p.set_matrix_green(slint::Color::from_rgb_u8(0xFE, 0x2E, 0x4B));
            p.set_matrix_dim(slint::Color::from_rgb_u8(0x4B, 0x4A, 0x4B));
            p.set_matrix_bg(slint::Color::from_rgb_u8(0x0F, 0x0E, 0x0E));
            p.set_matrix_panel(slint::Color::from_rgb_u8(0x16, 0x13, 0x16));
            p.set_matrix_line(slint::Color::from_rgb_u8(0x2A, 0x28, 0x2A));
            p.set_matrix_text(slint::Color::from_rgb_u8(0xFF, 0xFF, 0xFF));
            p.set_matrix_warn(slint::Color::from_rgb_u8(0xFE, 0x2E, 0x4B));
        }
        2 => {
            p.set_matrix_green(slint::Color::from_rgb_u8(0x2F, 0x5B, 0xFF));
            p.set_matrix_dim(slint::Color::from_rgb_u8(0x0B, 0x1A, 0x5C));
            p.set_matrix_bg(slint::Color::from_rgb_u8(0x0B, 0x0F, 0x14));
            p.set_matrix_panel(slint::Color::from_rgb_u8(0x12, 0x18, 0x22));
            p.set_matrix_line(slint::Color::from_rgb_u8(0x1E, 0x2A, 0x40));
            p.set_matrix_text(slint::Color::from_rgb_u8(0xFF, 0xFF, 0xFF));
            p.set_matrix_warn(slint::Color::from_rgb_u8(0xD4, 0xF5, 0x3C));
        }
        3 => {
            p.set_matrix_green(slint::Color::from_rgb_u8(0x03, 0xD2, 0x6F));
            p.set_matrix_dim(slint::Color::from_rgb_u8(0x01, 0x46, 0x51));
            p.set_matrix_bg(slint::Color::from_rgb_u8(0x16, 0x15, 0x14));
            p.set_matrix_panel(slint::Color::from_rgb_u8(0x1A, 0x1A, 0x18));
            p.set_matrix_line(slint::Color::from_rgb_u8(0x2A, 0x2A, 0x28));
            p.set_matrix_text(slint::Color::from_rgb_u8(0xEA, 0xF4, 0xF4));
            p.set_matrix_warn(slint::Color::from_rgb_u8(0xCE, 0xF4, 0x31));
        }
        4 => {
            p.set_matrix_green(slint::Color::from_rgb_u8(0x4A, 0xD1, 0xB0));
            p.set_matrix_dim(slint::Color::from_rgb_u8(0x1F, 0x2A, 0x44));
            p.set_matrix_bg(slint::Color::from_rgb_u8(0x2E, 0x2E, 0x2E));
            p.set_matrix_panel(slint::Color::from_rgb_u8(0x25, 0x25, 0x25));
            p.set_matrix_line(slint::Color::from_rgb_u8(0x3A, 0x3A, 0x3A));
            p.set_matrix_text(slint::Color::from_rgb_u8(0xDB, 0xDB, 0xDB));
            p.set_matrix_warn(slint::Color::from_rgb_u8(0xE1, 0xFF, 0x7C));
        }
        _ => {}
    }
    p.set_theme_index(index);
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
    msgs.push(make_message(placeholder, true, &ui.get_my_name(), is_group, use_ts));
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

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let ui = KryptosApp::new()?;

    apply_theme(&ui, 3);

    ui.set_my_name("anon".into());
    ui.set_my_avatar_letter("K".into());
    ui.set_my_avatar_color(random_color());
    ui.set_use_timestamp(false);
    ui.set_dht_enabled(true);
    ui.set_lan_enabled(false);
    ui.set_allow_nickname_discovery(true);

    // Начальные чаты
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
             "Вы".into(),
             "Алиса".into(),
             "Борис".into(),
            ]))),
            is_admin: true,
            avatar_image: slint::Image::default(),
        },
    ]));

    let chats_filtered = Rc::new(FilterModel::new(chats_original.clone(), |_| true));
    ui.set_chats(slint::ModelRc::new(chats_filtered));

    // Поиск
    let ui_weak = ui.as_weak();
    let chats_for_search = chats_original.clone();
    ui.on_search_changed(move |query| {
        if let Some(ui) = ui_weak.upgrade() {
            let q = query.to_lowercase();
            let filtered = FilterModel::new(chats_for_search.clone(), move |chat| {
                if q.is_empty() {
                    return true;
                }
                chat.name.to_lowercase().contains(&q)
                    || chat.last_message.to_lowercase().contains(&q)
            });
            ui.set_chats(slint::ModelRc::new(filtered));
        }
    });

    // Темы
    let ui_weak = ui.as_weak();
    ui.on_theme_changed(move |index| {
        if let Some(ui) = ui_weak.upgrade() {
            apply_theme(&ui, index);
        }
    });

    // Истории
    let yesterday = Local::now() - Duration::days(1);
    let two_days_ago = Local::now() - Duration::days(2);
    let use_ts = false;

    let mut histories: HashMap<String, Rc<VecModel<MessageData>>> = HashMap::new();
    histories.insert("Алиса".into(), Rc::new(VecModel::from(vec![
        make_message_at("Это было два дня назад", false, "Алиса", false, two_days_ago, use_ts),
        make_message_at("[фото]", false, "Алиса", false, yesterday, use_ts),
        make_message_at("А это вчера", false, "Алиса", false, yesterday, use_ts),
        make_message("Привет 👋", false, "Алиса", false, use_ts),
        make_message("Скинь ключ, плиз 🔑", false, "Алиса", false, use_ts),
    ])));
    histories.insert("Борис".into(), Rc::new(VecModel::from(vec![
        make_message_at("Вчерашнее сообщение", true, "Вы", false, yesterday, use_ts),
        make_message_at("[файл]", true, "Вы", false, yesterday, use_ts),
        make_message("Слушай, зашифровал файл", true, "Вы", false, use_ts),
        make_message("Готово, зашифровал", false, "Борис", false, use_ts),
    ])));
    histories.insert("Kryptos Group".into(), Rc::new(VecModel::from(vec![
        make_message_at("Вчера в группе", false, "Алиса", true, yesterday, use_ts),
        make_message("Всем привет", false, "Алиса", true, use_ts),
        make_message("Новый peer подключился", false, "Система", true, use_ts),
    ])));
    let histories: Histories = Rc::new(RefCell::new(histories));

    // QR
    let peer_id = "kryptos://peer/12D3KooWQ8f3nJ9xL2mP4vR7tY1cB6hD5aE0sF";
    ui.set_peer_id(peer_id.into());
    ui.set_qr_code(qr_image(peer_id));

    // Профиль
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
            let letter = first_letter(&name);
            ui.set_my_name(name);
            ui.set_my_avatar_letter(letter.into());
            ui.set_my_avatar_color(random_color());
            ui.set_app_state("ready".into());
        }
    });

    // Аватарка по клику
    let ui_weak = ui.as_weak();
    ui.on_pick_avatar(move || {
        if let Some(ui) = ui_weak.upgrade() {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("Images", &["png", "jpg", "jpeg", "webp"])
                .pick_file()
            {
                if let Ok(img) = slint::Image::load_from_path(&path) {
                    ui.set_my_avatar_image(img);
                }
            }
        }
    });

    // Открытие чата
    let ui_weak = ui.as_weak();
    let chats_clone = chats_original.clone();
    let histories_clone = histories.clone();
    ui.on_open_chat(move |index| {
        if let Some(ui) = ui_weak.upgrade() {
            let filtered = ui.get_chats();
            if index >= 0 && (index as usize) < filtered.row_count() {
                if let Some(chat) = filtered.row_data(index as usize) {
                    let name = chat.name.to_string();
                    for i in 0..chats_clone.row_count() {
                        if let Some(mut c) = chats_clone.row_data(i) {
                            if c.name == name {
                                c.unread = 0;
                                chats_clone.set_row_data(i, c);
                                break;
                            }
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
                    let subtitle = if chat.is_group {
                        format!("{} участников", chat.members.row_count())
                    } else {
                        "в сети".to_string()
                    };
                    ui.set_chat_subtitle(subtitle.into());
                    ui.set_chat_is_group(chat.is_group);
                    ui.set_chat_is_admin(chat.is_admin);
                    ui.set_chat_members(chat.members.clone());
                }
            }
        }
    });

    // Назад
    let ui_weak = ui.as_weak();
    ui.on_back_to_list(move || {
        if let Some(ui) = ui_weak.upgrade() {
            ui.set_active_chat(-1);
        }
    });

    // Настройки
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

    // Переключатели настроек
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
    ui.on_toggle_lan(move |v| {
        if let Some(ui) = ui_weak.upgrade() {
            ui.set_lan_enabled(v);
        }
    });
    let ui_weak = ui.as_weak();
    ui.on_toggle_nickname(move |v| {
        if let Some(ui) = ui_weak.upgrade() {
            ui.set_allow_nickname_discovery(v);
        }
    });

    // QR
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

    // Переименование собеседника
    let ui_weak = ui.as_weak();
    let chats_clone = chats_original.clone();
    let histories_clone = histories.clone();
    ui.on_save_peer(move |old_name, new_name, _letter| {
        if let Some(ui) = ui_weak.upgrade() {
            for i in 0..chats_clone.row_count() {
                if let Some(mut c) = chats_clone.row_data(i) {
                    if c.name == old_name {
                        c.name = new_name.clone();
                        c.avatar_letter = first_letter(&new_name).into();
                        chats_clone.set_row_data(i, c);
                        break;
                    }
                }
            }
            let mut map = histories_clone.borrow_mut();
            if let Some(hist) = map.remove(&old_name.to_string()) {
                map.insert(new_name.to_string(), hist);
            }
            ui.set_chat_title(new_name);
        }
    });

    // Вложения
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

    // Отправка
    let ui_weak = ui.as_weak();
    let histories_clone = histories.clone();
    let chats_clone = chats_original.clone();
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
            chat.name.to_lowercase().contains(&q)
                || chat.last_message.to_lowercase().contains(&q)
        });
        ui.set_chats(slint::ModelRc::new(filtered_new));

        ui.set_active_chat(0);
        ui.set_input_text("".into());
    });

    // Создание группы
    let ui_weak = ui.as_weak();
    let chats_clone = chats_original.clone();
    ui.on_create_group(move |name| {
        if let Some(ui) = ui_weak.upgrade() {
            let letter = first_letter(&name);
            let color = random_color();
            let new_chat = ChatData {
                name: name.clone().into(),
                last_message: "Группа создана".into(),
                time: "сейчас".into(),
                unread: 0,
                avatar_letter: letter.into(),
                avatar_color: color,
                is_group: true,
                members: ModelRc::from(Rc::new(VecModel::from(vec!["Вы".into()]))),
                is_admin: true,
                avatar_image: slint::Image::default(),
            };
            let mut all: Vec<ChatData> = chats_clone.iter().collect();
            all.insert(0, new_chat);
            chats_clone.set_vec(all);

            let q = ui.get_search_query().to_lowercase();
            let filtered_new = FilterModel::new(chats_clone.clone(), move |chat| {
                if q.is_empty() {
                    return true;
                }
                chat.name.to_lowercase().contains(&q)
                    || chat.last_message.to_lowercase().contains(&q)
            });
            ui.set_chats(slint::ModelRc::new(filtered_new));
            ui.set_show_new_group(false);
        }
    });

    // Добавление друга
    let ui_weak = ui.as_weak();
    let chats_clone = chats_original.clone();
    ui.on_add_friend(move |name| {
        if let Some(ui) = ui_weak.upgrade() {
            let letter = first_letter(&name);
            let color = random_color();
            let new_chat = ChatData {
                name: name.clone().into(),
                last_message: "Начните переписку".into(),
                time: "сейчас".into(),
                unread: 0,
                avatar_letter: letter.into(),
                avatar_color: color,
                is_group: false,
                members: ModelRc::default(),
                is_admin: false,
                avatar_image: slint::Image::default(),
            };
            let mut all: Vec<ChatData> = chats_clone.iter().collect();
            all.insert(0, new_chat);
            chats_clone.set_vec(all);

            let q = ui.get_search_query().to_lowercase();
            let filtered_new = FilterModel::new(chats_clone.clone(), move |chat| {
                if q.is_empty() {
                    return true;
                }
                chat.name.to_lowercase().contains(&q)
                    || chat.last_message.to_lowercase().contains(&q)
            });
            ui.set_chats(slint::ModelRc::new(filtered_new));
            ui.set_show_add_friend(false);
        }
    });

    // Удаление участника (только админ)
    let ui_weak = ui.as_weak();
    let chats_clone = chats_original.clone();
    ui.on_remove_member(move |chat_name, member| {
        if let Some(ui) = ui_weak.upgrade() {
            for i in 0..chats_clone.row_count() {
                if let Some(mut c) = chats_clone.row_data(i) {
                    if c.name == chat_name && c.is_group && c.is_admin {
                        let mut members: Vec<SharedString> = c.members.iter().collect();
                        members.retain(|m| m.as_str() != member.as_str());
                        c.members = ModelRc::from(Rc::new(VecModel::from(members)));
                        chats_clone.set_row_data(i, c);
                        break;
                    }
                }
            }
            if let Some(chat) = chats_clone.iter().find(|c| c.name == chat_name) {
                ui.set_chat_members(chat.members.clone());
                ui.set_chat_subtitle(format!("{} участников", chat.members.row_count()).into());
            }
        }
    });

    // Загрузка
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