#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod native;
mod shortcut;
mod state;
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use state::*;
use std::{cell::RefCell, path::PathBuf, rc::Rc};
slint::include_modules!();

struct Controller {
    board: Board,
    store: Store,
    history: Vec<Vec<Column>>,
    edit_group: Option<(u64, String)>,
    hwnd: isize,
    failed: bool,
    preferences: slint::Weak<PreferencesWindow>,
}
impl Controller {
    fn checkpoint(&mut self) {
        if self.history.len() >= 80 {
            self.history.remove(0);
        }
        self.history.push(self.board.columns.clone());
        self.edit_group = None;
    }
    fn edit_checkpoint(&mut self, id: u64, field: &str) {
        let group = Some((id, field.to_string()));
        if self.edit_group != group {
            self.checkpoint();
            self.edit_group = group;
        }
    }
    fn save(&mut self, ui: &App) {
        match self.store.save(&self.board) {
            Ok(()) => {
                if self.failed {
                    ui.set_notice("".into());
                }
                self.failed = false;
                ui.set_save_error(false);
                ui.set_save_status("Salvo neste dispositivo".into());
            }
            Err(e) => {
                self.failed = true;
                ui.set_save_error(true);
                ui.set_save_status("Falha ao salvar — tente novamente".into());
                ui.set_notice(
                    format!("Seus dados continuam na memória. Não feche antes de resolver: {e}")
                        .into(),
                );
            }
        }
        ui.set_can_undo(!self.history.is_empty());
        self.sync_preferences(ui);
    }
    fn models(&self, ui: &App) {
        ui.set_columns(ModelRc::new(VecModel::from(
            self.board
                .columns
                .iter()
                .map(|c| ColumnData {
                    id: c.id.to_string().into(),
                    name: c.name.clone().into(),
                    color: c.color.clone().into(),
                    color_target: c.color_target.clone().into(),
                    cards: ModelRc::new(VecModel::from(
                        c.cards
                            .iter()
                            .map(|t| CardData {
                                id: t.id.to_string().into(),
                                text: t.text.clone().into(),
                                tag: t.tag.clone().into(),
                                bold: t.bold,
                                italic: t.italic,
                            })
                            .collect::<Vec<_>>(),
                    )),
                })
                .collect::<Vec<_>>(),
        )));
        ui.set_can_undo(!self.history.is_empty());
        self.sync_preferences(ui);
    }
    fn settings(&self, ui: &App) {
        let s = &self.board.settings;
        ui.set_theme(s.theme.clone().into());
        ui.set_dark(s.theme == "Escuro" || (s.theme == "Sistema" && native::system_dark()));
        ui.global::<Colors>().set_dark(ui.get_dark());
        ui.set_font(s.font.clone().into());
        ui.set_font_size(s.font_size.clamp(10, 28));
        ui.set_wrap(s.wrap);
        ui.set_window_mode(s.mode.clone().into());
        ui.set_startup(s.startup);
        ui.set_opacity_value(s.opacity.clamp(60, 100));
        if self.hwnd != 0 {
            native::topmost(self.hwnd as _, false);
            native::opacity(self.hwnd as _, s.opacity.clamp(60, 100));
        }
        self.sync_preferences(ui);
    }
    fn update_card(&self, ui: &App, id: u64) {
        let columns = ui.get_columns();
        for (ci, col) in self.board.columns.iter().enumerate() {
            if let Some((ti, t)) = col.cards.iter().enumerate().find(|(_, t)| t.id == id) {
                if let Some(model) = columns.row_data(ci) {
                    if let Some(cards) = model.cards.as_any().downcast_ref::<VecModel<CardData>>() {
                        cards.set_row_data(
                            ti,
                            CardData {
                                id: t.id.to_string().into(),
                                text: t.text.clone().into(),
                                tag: t.tag.clone().into(),
                                bold: t.bold,
                                italic: t.italic,
                            },
                        );
                    }
                }
                return;
            }
        }
    }
    fn sync_preferences(&self, ui: &App) {
        if let Some(p) = self.preferences.upgrade() {
            let state = &self.board.settings;
            p.set_columns(ui.get_columns());
            p.set_color_column(ui.get_color_column());
            p.set_dark(ui.get_dark());
            p.global::<Colors>().set_dark(ui.get_dark());
            p.set_theme(state.theme.clone().into());
            p.set_font(state.font.clone().into());
            p.set_font_size(state.font_size.clamp(10, 28));
            p.set_wrap(state.wrap);
            p.set_window_mode(state.mode.clone().into());
            p.set_startup(state.startup);
            p.set_opacity_value(state.opacity.clamp(60, 100));
            p.set_hotkey_ok(ui.get_hotkey_ok());
            p.set_board_width(state.width.round() as i32);
            p.set_board_height(state.height.round() as i32);
            p.set_data_path(self.store.path().display().to_string().into());
            p.set_save_error(ui.get_save_error());
            p.set_save_status(ui.get_save_status());
        }
    }
    fn notify(&self, ui: &App, message: impl Into<slint::SharedString>) {
        let message = message.into();
        if let Some(p) = self
            .preferences
            .upgrade()
            .filter(|p| p.window().is_visible())
        {
            p.set_notice(message);
        } else {
            ui.set_notice(message);
        }
    }
    fn update_column(&self, ui: &App, index: usize) {
        let columns = ui.get_columns();
        if let (Some(model), Some(c)) = (
            columns.as_any().downcast_ref::<VecModel<ColumnData>>(),
            self.board.columns.get(index),
        ) {
            if let Some(mut row) = columns.row_data(index) {
                row.name = c.name.clone().into();
                row.color = c.color.clone().into();
                row.color_target = c.color_target.clone().into();
                model.set_row_data(index, row);
            }
        }
    }
    fn recover_normal(&mut self, ui: &App) {
        self.board.settings.mode = "Janela normal".into();
        self.settings(ui);
        self.save(ui);
        native::front(self.hwnd as _);
    }
    fn geometry(&mut self, ui: &App) {
        if let Some(r) = native::rect(self.hwnd as _) {
            let s = ui.window().size().to_logical(ui.window().scale_factor());
            self.board.settings.width = s.width as f64;
            self.board.settings.height = s.height as f64;
            self.board.settings.x = r.left;
            self.board.settings.y = r.top;
        }
    }
    fn bring_front(&mut self, _ui: &App) {
        native::front(self.hwnd as _);
    }
    fn commit(&mut self, ui: &App) {
        self.save(ui);
        self.models(ui);
    }
}
fn payload_id(d: &slint::DataTransfer) -> Option<u64> {
    d.user_data()
        .and_then(|v| v.downcast::<u64>().ok())
        .map(|v| *v)
        .or_else(|| {
            d.plain_text()
                .ok()?
                .strip_prefix(&format!("Taskboard/{}/", std::process::id()))?
                .parse()
                .ok()
        })
}
fn snapshot(ui: &App, path: &std::path::Path) -> Result<(), String> {
    snapshot_window(ui.window(), path)
}
fn snapshot_window(window: &slint::Window, path: &std::path::Path) -> Result<(), String> {
    let pixels = window.take_snapshot().map_err(|e| e.to_string())?;
    let f = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut encoder = png::Encoder::new(f, pixels.width(), pixels.height());
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
    writer
        .write_image_data(pixels.as_bytes())
        .map_err(|e| e.to_string())?;
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        native::error(&e);
        std::process::exit(1);
    }
}
fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let dir = args
        .iter()
        .position(|a| a == "--data-dir")
        .and_then(|i| args.get(i + 1))
        .map(PathBuf::from)
        .unwrap_or_else(|| exe.parent().unwrap().join("data"));
    let dir = std::path::absolute(&dir).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("Não foi possível abrir a pasta de dados: {e}"))?;
    let dir = std::fs::canonicalize(&dir).map_err(|e| e.to_string())?;
    if args.iter().any(|a| a == "--shortcut-test") {
        let destination = dir.join("Taskboard.lnk");
        shortcut::create(exe.clone(), dir.clone(), Some(destination.clone()))?;
        shortcut::create(exe.clone(), dir.clone(), Some(destination.clone()))?;
        let link = shortcut::inspect(destination)?;
        if std::fs::canonicalize(&link.target).map_err(|e| e.to_string())?
            != std::fs::canonicalize(&exe).map_err(|e| e.to_string())?
        {
            return Err("O destino do atalho não confere.".into());
        }
        if PathBuf::from(&link.working_directory) != exe.parent().unwrap() {
            return Err("A pasta de trabalho do atalho não confere.".into());
        }
        std::fs::write(
            dir.join("shortcut-result.json"),
            serde_json::to_vec_pretty(&link).unwrap(),
        )
        .map_err(|e| e.to_string())?;
        return Ok(());
    }
    use std::hash::{Hash, Hasher};
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    dir.to_string_lossy().to_lowercase().hash(&mut hash);
    let Some(_instance) =
        native::Instance::acquire(&format!("Local\\Taskboard-{:x}", hash.finish()))
    else {
        if args.iter().any(|a| a == "--normal-window") {
            native::request_recover();
        } else {
            native::request_front();
        }
        return Ok(());
    };
    let store = Store::new(dir.clone());
    let (mut board, notice) = store.load()?;
    // Migrate legacy modes while preserving tasks and other preferences.
    if board.settings.mode != "Janela normal" {
        board.settings.mode = "Janela normal".into();
        store.save(&board)?;
    }
    if args.iter().any(|a| a == "--check-data") {
        store.save(&board)?;
        return Ok(());
    }
    slint::BackendSelector::new()
        .backend_name("winit".into())
        .renderer_name("software".into())
        .select()
        .map_err(|e| e.to_string())?;
    let ui = App::new().map_err(|e| e.to_string())?;
    let preferences = PreferencesWindow::new().map_err(|e| e.to_string())?;
    let c = Rc::new(RefCell::new(Controller {
        board,
        store,
        history: vec![],
        edit_group: None,
        hwnd: 0,
        failed: false,
        preferences: preferences.as_weak(),
    }));
    {
        let mut c = c.borrow_mut();
        c.models(&ui);
        c.settings(&ui);
        ui.set_notice(notice.into());
        ui.set_data_path(c.store.path().display().to_string().into());
        let s = &c.board.settings;
        ui.window().set_size(slint::LogicalSize::new(
            s.width.clamp(660., 4000.) as f32,
            s.height.clamp(380., 2400.) as f32,
        ));
        ui.window()
            .set_position(slint::PhysicalPosition::new(s.x, s.y));
        c.save(&ui);
    }
    macro_rules! bind {($method:ident, |$ctl:ident,$view:ident $(,$arg:ident)*| $body:block)=>{{let weak=ui.as_weak();let controller=c.clone();ui.$method(move |$($arg),*|{if let Some($view)=weak.upgrade(){let mut $ctl=controller.borrow_mut();$body}});}};}
    bind!(on_add_card, |ctl, view, col| {
        if (col as usize) < ctl.board.columns.len() {
            ctl.checkpoint();
            if let Some(id) = ctl.board.add_card(col as usize) {
                view.set_focus_card(id.to_string().into());
                view.set_editing_card(id.to_string().into());
            }
            ctl.commit(&view);
        }
    });
    bind!(on_edit_card, |ctl, view, id, text| {
        if let Ok(id) = id.parse::<u64>() {
            ctl.edit_checkpoint(id, "text");
            if let Some(t) = ctl.board.card_mut(id) {
                t.text = text.to_string();
                ctl.save(&view);
                ctl.update_card(&view, id);
            }
        }
    });
    bind!(on_edit_tag, |ctl, view, id, text| {
        if let Ok(id) = id.parse::<u64>() {
            ctl.edit_checkpoint(id, "tag");
            if let Some(t) = ctl.board.card_mut(id) {
                t.tag = text.to_string();
                ctl.save(&view);
                ctl.update_card(&view, id);
            }
        }
    });
    bind!(on_delete_card, |ctl, view, id| {
        if let Ok(id) = id.parse::<u64>() {
            ctl.checkpoint();
            ctl.board.remove_card(id);
            ctl.commit(&view);
        }
    });
    bind!(on_format_card, |ctl, view, id, style| {
        if let Ok(id) = id.parse::<u64>() {
            ctl.checkpoint();
            if let Some(t) = ctl.board.card_mut(id) {
                if style == "bold" {
                    t.bold = !t.bold
                } else {
                    t.italic = !t.italic
                }
            }
            ctl.save(&view);
            ctl.update_card(&view, id);
        }
    });
    bind!(on_move_card, |ctl, view, id, col, pos| {
        if let Ok(id) = id.parse::<u64>() {
            ctl.checkpoint();
            ctl.board.move_card(id, col as usize, pos as usize);
            ctl.commit(&view);
        }
    });
    bind!(on_rename_column, |ctl, view, col, name| {
        let i = col as usize;
        if i < ctl.board.columns.len() {
            let id = ctl.board.columns[i].id;
            ctl.edit_checkpoint(id, "column");
            ctl.board.columns[i].name = name.to_string();
            ctl.update_column(&view, i);
            ctl.save(&view);
        }
    });
    bind!(on_add_column, |ctl, view| {
        if ctl.board.columns.len() < 12 {
            ctl.checkpoint();
            let id = ctl.board.next_id;
            ctl.board.next_id += 1;
            ctl.board.columns.push(Column {
                id,
                name: "Nova coluna".into(),
                cards: vec![],
                color: String::new(),
                color_target: "column".into(),
            });
            ctl.commit(&view);
        }
    });
    bind!(on_delete_column, |ctl, view, col| {
        let i = col as usize;
        if ctl.board.columns.len() > 1 && i < ctl.board.columns.len() {
            ctl.checkpoint();
            let removed = ctl.board.columns.remove(i);
            ctl.board.columns[0].cards.extend(removed.cards);
            ctl.commit(&view);
        }
    });
    bind!(on_undo, |ctl, view| {
        if let Some(columns) = ctl.history.pop() {
            ctl.board.columns = columns;
            ctl.edit_group = None;
            ctl.commit(&view);
        }
    });
    ui.on_payload(|id| {
        let mut d = slint::DataTransfer::default();
        if let Ok(id) = id.parse::<u64>() {
            d.set_user_data(Rc::new(id));
            d.set_plain_text(format!("Taskboard/{}/{}", std::process::id(), id).into());
        }
        d
    });
    ui.on_accepts(|d| payload_id(&d).is_some());
    bind!(on_dropped, |ctl, view, data, col, pos| {
        view.set_dragging(false);
        if let Some(id) = payload_id(&data) {
            ctl.checkpoint();
            ctl.board.move_card(id, col as usize, pos as usize);
            ctl.commit(&view);
        }
    });
    bind!(on_setting, |ctl, view, key, value| {
        match key.as_str() {
            "theme" if ["Sistema", "Claro", "Escuro"].contains(&value.as_str()) => {
                ctl.board.settings.theme = value.to_string()
            }
            "font" => ctl.board.settings.font = value.to_string(),
            "font_size" => {
                if let Ok(v) = value.parse::<i32>() {
                    ctl.board.settings.font_size = v.clamp(10, 28)
                }
            }
            "wrap" => ctl.board.settings.wrap = value == "true",
            "opacity" => {
                if let Ok(v) = value.parse::<i32>() {
                    ctl.board.settings.opacity = v.clamp(60, 100)
                }
            }
            "mode" => ctl.board.settings.mode = "Janela normal".into(),
            "startup" => {
                let enabled = value == "true";
                match native::startup(enabled, &std::env::current_exe().unwrap(), &ctl.store.dir) {
                    Ok(()) => ctl.board.settings.startup = enabled,
                    Err(e) => ctl.notify(&view, e),
                }
            }
            _ => {}
        }
        ctl.settings(&view);
        ctl.save(&view);
    });
    bind!(on_resize_window, |ctl, view, w, h| {
        if let (Ok(w), Ok(h)) = (w.parse::<f32>(), h.parse::<f32>()) {
            if w.is_finite() && h.is_finite() {
                view.window().set_size(slint::LogicalSize::new(
                    w.clamp(660., 4000.),
                    h.clamp(380., 2400.),
                ));
                ctl.board.settings.width = w.clamp(660., 4000.) as f64;
                ctl.board.settings.height = h.clamp(380., 2400.) as f64;
                ctl.save(&view);
            }
        }
    });
    bind!(on_select_card, |ctl, view, id| {
        ctl.edit_group = None;
        view.set_editing_card(id);
    });
    bind!(on_column_color, |ctl, view, col, color, target| {
        if (col as usize) < ctl.board.columns.len()
            && ["", "Sálvia", "Azul", "Lavanda", "Pêssego", "Rosa", "Areia"]
                .contains(&color.as_str())
            && ["column", "cards"].contains(&target.as_str())
        {
            ctl.checkpoint();
            let c = &mut ctl.board.columns[col as usize];
            c.color = color.to_string();
            c.color_target = target.to_string();
            ctl.commit(&view);
        }
    });
    ui.on_drag_tick({
        let weak = ui.as_weak();
        let controller = c.clone();
        move || {
            if let Some(ui) = weak.upgrade() {
                let hwnd = controller.borrow().hwnd;
                if let Some((x, y)) = native::cursor_in_window(hwnd as _) {
                    let scale = ui.window().scale_factor();
                    ui.invoke_drag_scroll(x / scale, y / scale);
                }
            }
        }
    });
    ui.on_prepare_drag({
        let weak = ui.as_weak();
        move |_id, x, y, w, h, mx, my| {
            if let Some(ui) = weak.upgrade() {
                let scale = ui.window().scale_factor();
                if let Ok(pixels) = ui.window().take_snapshot() {
                    let x = (x * scale).max(0.) as u32;
                    let y = (y * scale).max(0.) as u32;
                    let w = ((w * scale) as u32).min(pixels.width().saturating_sub(x));
                    let h = ((h * scale) as u32).min(pixels.height().saturating_sub(y));
                    if w == 0 || h == 0 {
                        return;
                    }
                    let pad = 8u32;
                    let mut ghost = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(
                        w + pad * 2,
                        h + pad * 2,
                    );
                    let out_width = ghost.width() as usize;
                    let input = pixels.as_bytes();
                    let output = ghost.make_mut_bytes();
                    for gy in 0..h + pad * 2 {
                        for gx in 0..w + pad * 2 {
                            let o = (gy as usize * out_width + gx as usize) * 4;
                            if gx >= pad && gx < pad + w && gy >= pad && gy < pad + h {
                                let px = gx - pad;
                                let py = gy - pad;
                                let radius = (8. * scale) as u32;
                                let cx = px.clamp(
                                    radius.min(w / 2),
                                    w.saturating_sub(radius + 1).max(w / 2),
                                );
                                let cy = py.clamp(
                                    radius.min(h / 2),
                                    h.saturating_sub(radius + 1).max(h / 2),
                                );
                                if (px as i32 - cx as i32).pow(2) + (py as i32 - cy as i32).pow(2)
                                    <= (radius as i32).pow(2)
                                {
                                    let i = (((y + py) * pixels.width() + x + px) * 4) as usize;
                                    output[o..o + 4].copy_from_slice(&input[i..i + 4]);
                                }
                            } else if gx > 3 && gx < w + pad + 4 && gy > 5 && gy < h + pad + 6 {
                                output[o + 3] = 35;
                            }
                        }
                    }
                    ui.set_drag_preview(slint::Image::from_rgba8(ghost));
                    ui.set_drag_offset_x((mx * scale) as i32 + pad as i32);
                    ui.set_drag_offset_y((my * scale) as i32 + pad as i32);
                }
            }
        }
    });
    ui.on_preferences_toggled({
        let weak = ui.as_weak();
        let prefs = preferences.as_weak();
        let controller = c.clone();
        move |open, _color| {
            if let (Some(ui), Some(p)) = (weak.upgrade(), prefs.upgrade()) {
                controller.borrow().sync_preferences(&ui);
                if open {
                    let was_visible = p.window().is_visible();
                    let _ = p.show();
                    if !was_visible {
                        let c = controller.borrow();
                        let area = native::desktop_bounds();
                        let scale = ui.window().scale_factor();
                        let pw = (360. * scale) as i32;
                        let ph = (660. * scale) as i32;
                        let (left, right, top) = native::rect(c.hwnd as _)
                            .map(|r| (r.left, r.right, r.top))
                            .unwrap_or((
                                c.board.settings.x,
                                c.board.settings.x + c.board.settings.width as i32,
                                c.board.settings.y,
                            ));
                        let x = if right + 12 + pw <= area.right {
                            right + 12
                        } else if left - 12 - pw >= area.left {
                            left - 12 - pw
                        } else {
                            (right - pw).clamp(area.left, (area.right - pw).max(area.left))
                        };
                        let y = top.clamp(area.top, (area.bottom - ph).max(area.top));
                        p.window().set_position(slint::PhysicalPosition::new(x, y));
                    }
                    let weak = p.as_weak();
                    let dark = ui.get_dark();
                    slint::Timer::single_shot(std::time::Duration::from_millis(80), move || {
                        if weak.upgrade().is_some() {
                            let hwnd = native::own_window_named("Taskboard — Preferências");
                            native::style_preferences(hwnd, dark);
                            native::front(hwnd);
                        }
                    });
                } else {
                    let _ = p.hide();
                }
            }
        }
    });
    preferences.window().on_close_requested({
        let weak = ui.as_weak();
        move || {
            if let Some(ui) = weak.upgrade() {
                ui.set_preferences(false);
            }
            slint::CloseRequestResponse::HideWindow
        }
    });
    macro_rules! forward_preferences {($register:ident,$invoke:ident,[$($arg:ident),*])=>{{let weak=ui.as_weak();preferences.$register(move|$($arg),*|{if let Some(ui)=weak.upgrade(){ui.$invoke($($arg),*);}});}};}
    forward_preferences!(on_setting, invoke_setting, [key, value]);
    forward_preferences!(
        on_column_color,
        invoke_column_color,
        [column, color, target]
    );
    forward_preferences!(on_rename_column, invoke_rename_column, [column, name]);
    forward_preferences!(on_add_column, invoke_add_column, []);
    forward_preferences!(on_delete_column, invoke_delete_column, [column]);
    forward_preferences!(on_resize_window, invoke_resize_window, [width, height]);
    forward_preferences!(on_front, invoke_front, []);
    forward_preferences!(on_back_to_mode, invoke_back_to_mode, []);
    forward_preferences!(on_create_shortcut, invoke_create_shortcut, []);
    ui.on_minimize({
        let weak = ui.as_weak();
        move || {
            if let Some(ui) = weak.upgrade() {
                ui.window().set_minimized(true);
            }
        }
    });
    bind!(on_front, |ctl, view| {
        ctl.bring_front(&view);
    });
    ui.on_create_shortcut({
        let weak = ui.as_weak();
        let controller = c.clone();
        move || {
            if let Some(ui) = weak.upgrade() {
                let data = controller.borrow().store.dir.clone();
                match std::env::current_exe()
                    .map_err(|e| e.to_string())
                    .and_then(|exe| shortcut::create(exe, data, None))
                {
                    Ok(_path) => controller
                        .borrow()
                        .notify(&ui, "Atalho criado na área de trabalho."),
                    Err(e) => controller.borrow().notify(&ui, e),
                }
            }
        }
    });
    bind!(on_exit_app, |ctl, view| {
        ctl.geometry(&view);
        ctl.save(&view);
        if !ctl.failed {
            let _ = slint::quit_event_loop();
        }
    });
    ui.window().on_close_requested({
        let weak = ui.as_weak();
        move || {
            if let Some(ui) = weak.upgrade() {
                ui.invoke_exit_app();
            }
            slint::CloseRequestResponse::KeepWindowShown
        }
    });
    ui.show().map_err(|e| e.to_string())?;
    let weak = ui.as_weak();
    let init = c.clone();
    slint::Timer::single_shot(std::time::Duration::from_millis(100), move || {
        if let Some(ui) = weak.upgrade() {
            let hwnd = native::own_window();
            if hwnd.is_null() {
                ui.set_notice("Não foi possível conectar as funções nativas de janela.".into());
                return;
            }
            init.borrow_mut().hwnd = hwnd as isize;
            let weak = ui.as_weak();
            let events = init.clone();
            let hotkey = native::install(hwnd, move |event| {
                let weak = weak.clone();
                let events = events.clone();
                slint::Timer::single_shot(std::time::Duration::ZERO, move || {
                    if let Some(ui) = weak.upgrade() {
                        let mut c = events.borrow_mut();
                        match event {
                            native::GEOMETRY => {
                                c.geometry(&ui);
                                c.save(&ui);
                            }
                            native::FRONT => c.bring_front(&ui),
                            native::RECOVER => c.recover_normal(&ui),
                            native::THEME => c.settings(&ui),
                            _ => {}
                        }
                    }
                });
            });
            ui.set_hotkey_ok(hotkey);
            {
                let mut c = init.borrow_mut();
                c.settings(&ui);
            }
            unsafe {
                use windows_sys::Win32::UI::WindowsAndMessaging::*;
                let x = GetSystemMetrics(SM_XVIRTUALSCREEN);
                let y = GetSystemMetrics(SM_YVIRTUALSCREEN);
                let w = GetSystemMetrics(SM_CXVIRTUALSCREEN);
                let h = GetSystemMetrics(SM_CYVIRTUALSCREEN);
                let s = &init.borrow().board.settings;
                if s.x < x - 500 || s.x > x + w - 80 || s.y < y || s.y > y + h - 48 {
                    ui.window()
                        .set_position(slint::PhysicalPosition::new(x + 40, y + 40));
                }
            }
        }
    });
    if args.iter().any(|a| a == "--smoke-test") {
        if !args.iter().any(|a| a == "--data-dir") {
            return Err("O teste exige --data-dir separado.".into());
        }
        let weak = ui.as_weak();
        let test = c.clone();
        slint::Timer::single_shot(std::time::Duration::from_millis(700), move || {
            if let Some(ui) = weak.upgrade() {
                let result = (|| -> Result<(), String> {
                    let id = test.borrow().board.next_id;
                    ui.invoke_add_card(0);
                    let first = id.to_string();
                    ui.invoke_edit_card(first.clone().into(), "Orçamento mensal\nCafé ☕".into());
                    ui.invoke_edit_tag(first.clone().into(), "Finanças".into());
                    ui.invoke_format_card(first.clone().into(), "bold".into());
                    ui.invoke_add_card(0);
                    let second = test.borrow().board.next_id - 1;
                    ui.invoke_edit_card(second.to_string().into(), "Segunda tarefa".into());
                    ui.invoke_select_card("".into());
                    // Render first: model changes above have not yet reached a frame.
                    snapshot(&ui, &test.borrow().store.dir.join("before-drag.png"))?;
                    use slint::platform::{PointerEventButton, WindowEvent};
                    ui.window().dispatch_event(WindowEvent::PointerMoved {
                        position: slint::LogicalPosition::new(120., 141.),
                    });
                    eprintln!(
                        "press {:?}",
                        ui.window()
                            .dispatch_event_with_result(WindowEvent::PointerPressed {
                                position: slint::LogicalPosition::new(120., 141.),
                                button: PointerEventButton::Left
                            })
                    );
                    eprintln!(
                        "move {:?}",
                        ui.window()
                            .dispatch_event_with_result(WindowEvent::PointerMoved {
                                position: slint::LogicalPosition::new(132., 141.)
                            })
                    );
                    eprintln!(
                        "target {:?}",
                        ui.window()
                            .dispatch_event_with_result(WindowEvent::PointerMoved {
                                position: slint::LogicalPosition::new(470., 390.)
                            })
                    );
                    snapshot(&ui, &test.borrow().store.dir.join("drag-preview.png"))?;
                    let preview_ok = ui.get_drag_preview().size().width > 0;
                    eprintln!(
                        "release {:?}",
                        ui.window()
                            .dispatch_event_with_result(WindowEvent::PointerReleased {
                                position: slint::LogicalPosition::new(470., 390.),
                                button: PointerEventButton::Left
                            })
                    );
                    let drag_ok = test.borrow().board.columns[1]
                        .cards
                        .iter()
                        .any(|c| c.id == id);
                    if !drag_ok {
                        ui.invoke_move_card(first.clone().into(), 1, 0);
                    }
                    ui.invoke_move_card(first.clone().into(), 0, 2);
                    snapshot(&ui, &test.borrow().store.dir.join("before-reorder.png"))?;
                    ui.window().dispatch_event(WindowEvent::PointerMoved {
                        position: slint::LogicalPosition::new(120., 193.),
                    });
                    ui.window().dispatch_event(WindowEvent::PointerPressed {
                        position: slint::LogicalPosition::new(120., 193.),
                        button: PointerEventButton::Left,
                    });
                    ui.window().dispatch_event(WindowEvent::PointerMoved {
                        position: slint::LogicalPosition::new(132., 193.),
                    });
                    ui.window().dispatch_event(WindowEvent::PointerMoved {
                        position: slint::LogicalPosition::new(130., 141.),
                    });
                    ui.window().dispatch_event(WindowEvent::PointerReleased {
                        position: slint::LogicalPosition::new(130., 141.),
                        button: PointerEventButton::Left,
                    });
                    let reorder_ok = test.borrow().board.columns[0]
                        .cards
                        .first()
                        .is_some_and(|c| c.id == id);
                    ui.invoke_move_card(first.clone().into(), 1, 0);

                    let payload = ui.invoke_payload(first.clone().into());
                    if !ui.invoke_accepts(payload.clone()) {
                        return Err("Payload de arraste recusado.".into());
                    }
                    ui.invoke_dropped(payload, 1, 0);
                    ui.invoke_delete_card(second.to_string().into());
                    ui.invoke_undo();
                    ui.invoke_column_color(0, "Sálvia".into(), "column".into());
                    ui.invoke_column_color(1, "Azul".into(), "cards".into());
                    ui.invoke_column_color(2, "Lavanda".into(), "column".into());
                    // Exercise the visible add-column button using actual pointer events.
                    ui.window().take_snapshot().map_err(|e| e.to_string())?;
                    let old_columns = test.borrow().board.columns.len();
                    ui.window().dispatch_event(WindowEvent::PointerPressed {
                        position: slint::LogicalPosition::new(912., 91.),
                        button: PointerEventButton::Left,
                    });
                    ui.window().dispatch_event(WindowEvent::PointerReleased {
                        position: slint::LogicalPosition::new(912., 91.),
                        button: PointerEventButton::Left,
                    });
                    let add_column_ok = test.borrow().board.columns.len() == old_columns + 1;
                    if add_column_ok {
                        ui.invoke_delete_column(old_columns as i32);
                    }
                    for (col, title) in [
                        (0, "Organizar arquivos"),
                        (0, "Separar prioridades"),
                        (0, "Agendar revisão"),
                        (2, "Preparar lista da semana"),
                        (2, "Conferir tarefas"),
                    ] {
                        ui.invoke_add_card(col);
                        let added = test.borrow().board.next_id - 1;
                        ui.invoke_edit_card(added.to_string().into(), title.into());
                    }
                    ui.invoke_select_card("".into());
                    ui.invoke_setting("font_size".into(), "14".into());
                    ui.invoke_setting("theme".into(), "Escuro".into());
                    let hwnd = test.borrow().hwnd as windows_sys::Win32::Foundation::HWND;
                    ui.invoke_setting("mode".into(), "legacy-desktop".into());
                    ui.invoke_setting("mode".into(), "legacy-topmost".into());
                    let normal_only = test.borrow().board.settings.mode == "Janela normal"
                        && unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetParent(hwnd) }
                            .is_null()
                        && (unsafe {
                            windows_sys::Win32::UI::WindowsAndMessaging::GetWindowLongPtrW(
                                hwnd,
                                windows_sys::Win32::UI::WindowsAndMessaging::GWL_EXSTYLE,
                            )
                        } & windows_sys::Win32::UI::WindowsAndMessaging::WS_EX_TOPMOST
                            as isize)
                            == 0;
                    std::thread::sleep(std::time::Duration::from_millis(160));
                    slint::platform::update_timers_and_animations();
                    // A compact card opens an inline editor on click and closes on free space.
                    ui.window().take_snapshot().map_err(|e| e.to_string())?;
                    ui.window().dispatch_event(WindowEvent::PointerPressed {
                        position: slint::LogicalPosition::new(120., 141.),
                        button: PointerEventButton::Left,
                    });
                    ui.window().dispatch_event(WindowEvent::PointerReleased {
                        position: slint::LogicalPosition::new(120., 141.),
                        button: PointerEventButton::Left,
                    });
                    let editing_ok = ui.get_editing_card() == second.to_string();
                    ui.window()
                        .dispatch_event(WindowEvent::KeyPressed { text: "!".into() });
                    ui.window()
                        .dispatch_event(WindowEvent::KeyReleased { text: "!".into() });
                    let keyboard_ok = {
                        let c = test.borrow();
                        let disk = c.store.load()?.0;
                        c.board
                            .columns
                            .iter()
                            .flat_map(|c| &c.cards)
                            .find(|c| c.id == second)
                            .is_some_and(|c| c.text.contains('!'))
                            && disk == c.board
                    };
                    ui.invoke_edit_card(second.to_string().into(), "Segunda tarefa".into());

                    std::thread::sleep(std::time::Duration::from_millis(160));
                    slint::platform::update_timers_and_animations();
                    snapshot(&ui, &test.borrow().store.dir.join("editing-card.png"))?;
                    ui.window().dispatch_event(WindowEvent::PointerPressed {
                        position: slint::LogicalPosition::new(470., 470.),
                        button: PointerEventButton::Left,
                    });
                    ui.window().dispatch_event(WindowEvent::PointerReleased {
                        position: slint::LogicalPosition::new(470., 470.),
                        button: PointerEventButton::Left,
                    });
                    let compact_ok = ui.get_editing_card().is_empty();
                    std::thread::sleep(std::time::Duration::from_millis(160));
                    slint::platform::update_timers_and_animations();
                    let board_width = ui.get_board_width();
                    let board_height = ui.get_board_height();
                    ui.set_preferences(true);
                    ui.invoke_preferences_toggled(true, 0);
                    let prefs = test
                        .borrow()
                        .preferences
                        .upgrade()
                        .ok_or("Preferências não criadas")?;
                    snapshot(
                        &ui,
                        &test.borrow().store.dir.join("board-with-preferences.png"),
                    )?;
                    snapshot_window(
                        prefs.window(),
                        &test.borrow().store.dir.join("dark-preferences.png"),
                    )?;
                    let preferences_independent = prefs.window().is_visible()
                        && ui.get_board_width() == board_width
                        && ui.get_board_height() == board_height;
                    let old_count = test.borrow().board.columns[0].cards.len();
                    ui.window().dispatch_event(WindowEvent::PointerPressed {
                        position: slint::LogicalPosition::new(145., 551.),
                        button: PointerEventButton::Left,
                    });
                    ui.window().dispatch_event(WindowEvent::PointerReleased {
                        position: slint::LogicalPosition::new(145., 551.),
                        button: PointerEventButton::Left,
                    });
                    let board_usable_with_settings =
                        test.borrow().board.columns[0].cards.len() == old_count + 1;
                    if board_usable_with_settings {
                        let id = test.borrow().board.next_id - 1;
                        ui.invoke_delete_card(id.to_string().into());
                        ui.invoke_select_card("".into());
                    }
                    prefs.window().dispatch_event(WindowEvent::PointerScrolled {
                        position: slint::LogicalPosition::new(180., 500.),
                        delta_x: 0.,
                        delta_y: -1500.,
                    });
                    snapshot_window(
                        prefs.window(),
                        &test.borrow().store.dir.join("preferences-bottom.png"),
                    )?;
                    ui.set_preferences(false);
                    ui.invoke_preferences_toggled(false, 0);
                    snapshot(&ui, &test.borrow().store.dir.join("dark-board.png"))?;
                    ui.invoke_setting("theme".into(), "Claro".into());
                    ui.window().take_snapshot().map_err(|e| e.to_string())?;
                    std::thread::sleep(std::time::Duration::from_millis(150));
                    slint::platform::update_timers_and_animations();
                    snapshot(&ui, &test.borrow().store.dir.join("light-board.png"))?;
                    ui.invoke_setting("theme".into(), "Escuro".into());
                    let mut controller = test.borrow_mut();
                    controller.geometry(&ui);
                    controller.save(&ui);
                    if controller.failed {
                        return Err("O salvamento do teste falhou.".into());
                    }
                    let loaded = controller.store.load()?.0;
                    if loaded != controller.board {
                        return Err("O disco difere do estado em memória.".into());
                    }
                    if loaded.columns[1].cards.last().map(|c| c.text.as_str())
                        != Some("Orçamento mensal\nCafé ☕")
                    {
                        return Err("Movimentação/edição não persistiu.".into());
                    }
                    let mut report = serde_json::json!({"callbacks_and_disk":"passed","drag_between_columns":drag_ok,"drag_reorder":reorder_ok,"drag_preview":preview_ok,"visible_add_column":add_column_ok,"edit_on_click":editing_ok,"keyboard_autosave":keyboard_ok,"idle_drag_timer_stopped":!ui.get_dragging(),"preferences_independent":preferences_independent,"board_usable_with_preferences":board_usable_with_settings,"compact_on_outside_click":compact_ok,"normal_window_only":normal_only,"board":loaded});
                    let path = controller.store.dir.join("smoke-result.json");
                    let dir = controller.store.dir.clone();
                    drop(controller);
                    ui.set_notice("Aviso de teste: mensagem longa que deve aparecer em uma única linha, sem reduzir ou deslocar o quadro e desaparecer automaticamente.".into());
                    snapshot(&ui, &dir.join("toast.png"))?;
                    report["toast_does_not_resize_board"] = serde_json::json!(
                        ui.get_board_width() == board_width
                            && ui.get_board_height() == board_height
                    );
                    let weak = ui.as_weak();
                    slint::Timer::single_shot(std::time::Duration::from_millis(3800), move || {
                        if let Some(ui) = weak.upgrade() {
                            report["toast_expired"] = serde_json::json!(ui.get_notice().is_empty());
                            let _ = snapshot(&ui, &dir.join("toast-expired.png"));
                        }
                        let _ = std::fs::write(path, serde_json::to_vec_pretty(&report).unwrap());
                        let _ = slint::quit_event_loop();
                    });
                    Ok(())
                })();
                if let Err(ref e) = result {
                    let _ = std::fs::write(test.borrow().store.dir.join("smoke-error.txt"), e);
                }
                if result.is_err() {
                    let _ = slint::quit_event_loop();
                }
            }
        });
    }
    slint::run_event_loop_until_quit().map_err(|e| e.to_string())?;
    Ok(())
}
