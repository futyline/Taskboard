use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::Write,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Card {
    pub id: u64,
    pub text: String,
    pub tag: String,
    pub bold: bool,
    pub italic: bool,
}
impl Default for Card {
    fn default() -> Self {
        Self {
            id: 0,
            text: String::new(),
            tag: String::new(),
            bold: false,
            italic: false,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Column {
    pub id: u64,
    pub name: String,
    pub cards: Vec<Card>,
    #[serde(default)]
    pub color: String,
    #[serde(default = "default_color_target")]
    pub color_target: String,
}
fn default_color_target() -> String {
    "column".into()
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub theme: String,
    pub font: String,
    pub font_size: i32,
    pub wrap: bool,
    pub mode: String,
    pub startup: bool,
    pub width: f64,
    pub height: f64,
    pub x: i32,
    pub y: i32,
    pub opacity: i32,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: "Sistema".into(),
            font: "Segoe UI".into(),
            font_size: 14,
            wrap: true,
            mode: "Janela normal".into(),
            startup: false,
            width: 960.,
            height: 620.,
            x: 120,
            y: 100,
            opacity: 100,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Board {
    pub version: u32,
    pub next_id: u64,
    pub columns: Vec<Column>,
    pub settings: Settings,
}
impl Default for Board {
    fn default() -> Self {
        Self {
            version: 1,
            next_id: 4,
            columns: vec![
                Column {
                    id: 1,
                    name: "A fazer".into(),
                    cards: vec![],
                    color: String::new(),
                    color_target: default_color_target(),
                },
                Column {
                    id: 2,
                    name: "Em andamento".into(),
                    cards: vec![],
                    color: String::new(),
                    color_target: default_color_target(),
                },
                Column {
                    id: 3,
                    name: "Concluído".into(),
                    cards: vec![],
                    color: String::new(),
                    color_target: default_color_target(),
                },
            ],
            settings: Settings::default(),
        }
    }
}
impl Board {
    pub fn add_card(&mut self, col: usize) -> Option<u64> {
        let column = self.columns.get_mut(col)?;
        let id = self.next_id;
        self.next_id += 1;
        column.cards.push(Card {
            id,
            ..Card::default()
        });
        Some(id)
    }
    pub fn card_mut(&mut self, id: u64) -> Option<&mut Card> {
        self.columns
            .iter_mut()
            .flat_map(|c| c.cards.iter_mut())
            .find(|c| c.id == id)
    }
    pub fn remove_card(&mut self, id: u64) -> bool {
        for c in &mut self.columns {
            if let Some(i) = c.cards.iter().position(|x| x.id == id) {
                c.cards.remove(i);
                return true;
            }
        }
        false
    }
    // Target index is measured in the destination list before removal.
    pub fn move_card(&mut self, id: u64, target: usize, index: usize) -> bool {
        if target >= self.columns.len() {
            return false;
        }
        let Some((source, pos)) = self
            .columns
            .iter()
            .enumerate()
            .find_map(|(i, c)| c.cards.iter().position(|x| x.id == id).map(|p| (i, p)))
        else {
            return false;
        };
        let item = self.columns[source].cards.remove(pos);
        let index = if source == target && pos < index {
            index.saturating_sub(1)
        } else {
            index
        };
        let index = index.min(self.columns[target].cards.len());
        self.columns[target].cards.insert(index, item);
        true
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.version != 1 {
            return Err(format!(
                "Versão de dados {} não suportada. O arquivo foi preservado.",
                self.version
            ));
        }
        if self.columns.is_empty() || self.columns.len() > 12 {
            return Err("O quadro precisa ter de 1 a 12 colunas.".into());
        }
        let mut ids = std::collections::HashSet::new();
        for c in &self.columns {
            if !ids.insert(c.id) {
                return Err("Identificador de coluna duplicado.".into());
            }
            for t in &c.cards {
                if !ids.insert(t.id) {
                    return Err("Identificador de tarefa duplicado.".into());
                }
            }
        }
        if ids.iter().any(|id| *id >= self.next_id) {
            return Err("Sequência de identificadores inválida.".into());
        }
        Ok(())
    }
}
pub struct Store {
    pub dir: PathBuf,
}
impl Store {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }
    pub fn path(&self) -> PathBuf {
        self.dir.join("taskboard.json")
    }
    fn read(path: &Path) -> Result<Board, String> {
        let bytes = fs::read(path).map_err(|e| e.to_string())?;
        let b: Board = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        b.validate()?;
        Ok(b)
    }
    pub fn load(&self) -> Result<(Board, String), String> {
        let path = self.path();
        if !path.exists() {
            if self.dir.join("taskboard.bak").exists() {
                let b = Self::read(&self.dir.join("taskboard.bak"))?;
                return Ok((
                    b,
                    "Arquivo principal ausente; cópia de recuperação restaurada.".into(),
                ));
            }
            return Ok((Board::default(), String::new()));
        }
        match Self::read(&path) {
            Ok(b) => Ok((b, String::new())),
            Err(error) => {
                // Never downgrade a file written by a newer application.
                if let Ok(v) = fs::read(&path).and_then(|x| {
                    serde_json::from_slice::<serde_json::Value>(&x).map_err(std::io::Error::other)
                }) {
                    if v["version"].as_u64().unwrap_or(1) > 1 {
                        return Err(error);
                    }
                }
                match Self::read(&self.dir.join("taskboard.bak")) {
                    Ok(b) => {
                        let stamp = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap_or_default()
                            .as_millis();
                        fs::rename(
                            &path,
                            self.dir.join(format!("taskboard.corrompido-{stamp}.json")),
                        )
                        .map_err(|e| e.to_string())?;
                        Ok((
                            b,
                            "Cópia de recuperação restaurada; arquivo original preservado.".into(),
                        ))
                    }
                    Err(_) => Err(format!(
                        "Não foi possível ler seus dados: {error}. Os arquivos foram preservados em {}.",
                        self.dir.display()
                    )),
                }
            }
        }
    }
    pub fn save(&self, b: &Board) -> Result<(), String> {
        b.validate()?;
        fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        let temp = self.dir.join("taskboard.tmp");
        let bytes = serde_json::to_vec_pretty(b).map_err(|e| e.to_string())?;
        {
            let mut f = File::create(&temp).map_err(|e| e.to_string())?;
            f.write_all(&bytes)
                .and_then(|_| f.sync_all())
                .map_err(|e| e.to_string())?;
        }
        let path = self.path();
        if path.exists() {
            fs::copy(&path, self.dir.join("taskboard.bak")).map_err(|e| e.to_string())?;
            fs::OpenOptions::new()
                .write(true)
                .open(self.dir.join("taskboard.bak"))
                .and_then(|f| f.sync_all())
                .map_err(|e| e.to_string())?;
        }
        atomic_replace(&temp, &path).map_err(|e| e.to_string())
    }
}
#[cfg(windows)]
pub(crate) fn atomic_replace(from: &Path, to: &Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn MoveFileExW(a: *const u16, b: *const u16, flags: u32) -> i32;
    }
    let a: Vec<u16> = from.as_os_str().encode_wide().chain(Some(0)).collect();
    let b: Vec<u16> = to.as_os_str().encode_wide().chain(Some(0)).collect();
    if unsafe { MoveFileExW(a.as_ptr(), b.as_ptr(), 0x1 | 0x8) } == 0 {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(())
    }
}
#[cfg(not(windows))]
fn atomic_replace(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::rename(from, to)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn column_colors_roundtrip_and_old_files_remain_compatible() {
        let s = store();
        let mut b = Board::default();
        b.columns[0].color = "Lavanda".into();
        b.columns[0].color_target = "cards".into();
        s.save(&b).unwrap();
        assert_eq!(s.load().unwrap().0, b);
        let mut old = serde_json::to_value(&b).unwrap();
        for c in old["columns"].as_array_mut().unwrap() {
            c.as_object_mut().unwrap().remove("color");
            c.as_object_mut().unwrap().remove("color_target");
        }
        let restored: Board = serde_json::from_value(old).unwrap();
        restored.validate().unwrap();
        assert_eq!(restored.columns[0].color, "");
        assert_eq!(restored.columns[0].color_target, "column");
        fs::remove_dir_all(s.dir).unwrap();
    }
    #[test]
    fn missing_primary_recovers_and_empty_object_is_rejected() {
        let s = store();
        let mut b = Board::default();
        b.add_card(0);
        s.save(&b).unwrap();
        s.save(&b).unwrap();
        fs::remove_file(s.path()).unwrap();
        assert_eq!(s.load().unwrap().0, b);
        fs::remove_file(s.dir.join("taskboard.bak")).unwrap();
        fs::write(s.path(), b"{}").unwrap();
        assert!(s.load().is_err());
        assert_eq!(fs::read(s.path()).unwrap(), b"{}");
        fs::remove_dir_all(s.dir).unwrap();
    }
    fn store() -> Store {
        let n = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        Store::new(std::env::temp_dir().join(format!("taskboard-test-{}-{n}", std::process::id())))
    }
    #[test]
    fn persistence_unicode_and_preferences() {
        let s = store();
        let mut b = Board::default();
        let id = b.add_card(0).unwrap();
        b.card_mut(id).unwrap().text = "Revisar orçamento\nCafé ☕".into();
        b.card_mut(id).unwrap().bold = true;
        b.settings.font_size = 20;
        b.settings.x = -200;
        s.save(&b).unwrap();
        assert_eq!(s.load().unwrap().0, b);
        fs::remove_dir_all(s.dir).unwrap();
    }
    #[test]
    fn move_reorder_delete() {
        let mut b = Board::default();
        let a = b.add_card(0).unwrap();
        let z = b.add_card(0).unwrap();
        let c = b.add_card(0).unwrap();
        assert!(b.move_card(a, 0, 3));
        assert_eq!(
            b.columns[0].cards.iter().map(|c| c.id).collect::<Vec<_>>(),
            vec![z, c, a]
        );
        assert!(b.move_card(c, 2, 0));
        assert_eq!(b.columns[2].cards[0].id, c);
        assert!(!b.move_card(a, 99, 0));
        assert!(b.remove_card(z));
        assert!(!b.remove_card(z));
        b.validate().unwrap();
    }
    #[test]
    fn corruption_recovers_backup_preserves_original() {
        let s = store();
        let mut b = Board::default();
        b.add_card(0);
        s.save(&b).unwrap();
        b.add_card(1);
        s.save(&b).unwrap();
        fs::write(s.path(), b"{broken").unwrap();
        let (r, n) = s.load().unwrap();
        assert_eq!(r.columns[0].cards.len(), 1);
        assert!(n.contains("recuperação"));
        s.save(&r).unwrap();
        assert_eq!(s.load().unwrap().0, r);
        assert!(fs::read_dir(&s.dir).unwrap().any(|p| {
            p.unwrap()
                .file_name()
                .to_string_lossy()
                .contains("corrompido")
        }));
        fs::remove_dir_all(s.dir).unwrap();
    }
    #[test]
    fn newer_schema_and_invalid_data_are_preserved() {
        let s = store();
        fs::create_dir_all(&s.dir).unwrap();
        fs::write(s.path(), br#"{"version":2}"#).unwrap();
        assert!(s.load().is_err());
        assert!(s.path().exists());
        let mut b = Board::default();
        b.add_card(0);
        b.next_id = 1;
        assert!(s.save(&b).is_err());
        fs::remove_dir_all(s.dir).unwrap();
    }
    #[test]
    fn failed_write_keeps_last_saved_board() {
        let s = store();
        let b = Board::default();
        s.save(&b).unwrap();
        fs::create_dir(s.dir.join("taskboard.tmp")).unwrap();
        let mut changed = b.clone();
        changed.add_card(0);
        assert!(s.save(&changed).is_err());
        assert_eq!(s.load().unwrap().0, b);
        fs::remove_dir_all(s.dir).unwrap();
    }
}
