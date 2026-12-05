use std::{
    ffi::OsString,
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
};
use windows::{
    Win32::{System::Com::*, UI::Shell::*},
    core::{Interface, PCWSTR},
};

fn wide(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain(Some(0)).collect()
}
fn text(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
fn from_buffer(b: &[u16]) -> String {
    String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())])
}
struct Apartment;
impl Apartment {
    fn new() -> windows::core::Result<Self> {
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        }
        Ok(Self)
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe {
            CoUninitialize();
        }
    }
}

#[derive(Debug, serde::Serialize)]
pub struct ShortcutInfo {
    pub target: String,
    pub working_directory: String,
    pub arguments: String,
    pub description: String,
}
fn inspect_sta(path: &Path) -> windows::core::Result<ShortcutInfo> {
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        let persist: IPersistFile = link.cast()?;
        let path = wide(path);
        persist.Load(PCWSTR(path.as_ptr()), STGM_READ)?;
        let mut target = vec![0u16; 32768];
        link.GetPath(&mut target, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32)?;
        let mut dir = vec![0u16; 32768];
        link.GetWorkingDirectory(&mut dir)?;
        let mut args = vec![0u16; 32768];
        link.GetArguments(&mut args)?;
        let mut description = vec![0u16; 1024];
        link.GetDescription(&mut description)?;
        Ok(ShortcutInfo {
            target: from_buffer(&target),
            working_directory: from_buffer(&dir),
            arguments: from_buffer(&args),
            description: from_buffer(&description),
        })
    }
}
pub fn inspect(path: PathBuf) -> Result<ShortcutInfo, String> {
    std::thread::spawn(move || {
        let _com = Apartment::new().map_err(|e| e.to_string())?;
        inspect_sta(&path).map_err(|e| e.to_string())
    })
    .join()
    .map_err(|_| "Falha no leitor de atalhos do Windows.".to_string())?
}

/// The UI passes None: only the isolated test helper supplies a destination.
pub fn create(
    exe: PathBuf,
    data: PathBuf,
    destination: Option<PathBuf>,
) -> Result<PathBuf, String> {
    std::thread::spawn(move || -> Result<PathBuf, String> {
        let _com = Apartment::new().map_err(|e| {
            format!("Não foi possível iniciar o serviço de atalhos do Windows: {e}")
        })?;
        let destination = match destination {
            Some(p) => p,
            None => unsafe {
                let raw = SHGetKnownFolderPath(&FOLDERID_Desktop, KF_FLAG_DEFAULT, None).map_err(
                    |e| format!("Não foi possível localizar a área de trabalho do Windows: {e}"),
                )?;
                let desktop = PathBuf::from(OsString::from_wide(raw.as_wide()));
                CoTaskMemFree(Some(raw.0.cast()));
                desktop.join("Taskboard.lnk")
            },
        };
        let directory = exe
            .parent()
            .ok_or("O executável não tem uma pasta válida.")?;
        if !exe.is_file() {
            return Err("O executável do Taskboard não foi encontrado.".into());
        }
        let temp = destination.with_file_name(format!(".Taskboard-{}.lnk", std::process::id()));
        let result = (|| -> Result<(), String> {
            unsafe {
                let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)
                    .map_err(|e| e.to_string())?;
                let target = wide(&exe);
                let working = wide(directory);
                let args = text(&format!(
                    "--data-dir {}",
                    crate::native::quote_arg(&data.display().to_string())
                ));
                let description = text("Taskboard — quadro pessoal de tarefas");
                link.SetPath(PCWSTR(target.as_ptr()))
                    .map_err(|e| e.to_string())?;
                link.SetWorkingDirectory(PCWSTR(working.as_ptr()))
                    .map_err(|e| e.to_string())?;
                link.SetArguments(PCWSTR(args.as_ptr()))
                    .map_err(|e| e.to_string())?;
                link.SetDescription(PCWSTR(description.as_ptr()))
                    .map_err(|e| e.to_string())?;
                link.SetIconLocation(PCWSTR(target.as_ptr()), 0)
                    .map_err(|e| e.to_string())?;
                let persist: IPersistFile = link.cast().map_err(|e| e.to_string())?;
                let path = wide(&temp);
                persist
                    .Save(PCWSTR(path.as_ptr()), true)
                    .map_err(|e| e.to_string())?;
                std::fs::OpenOptions::new()
                    .write(true)
                    .open(&temp)
                    .and_then(|f| f.sync_all())
                    .map_err(|e| e.to_string())?;
                crate::state::atomic_replace(&temp, &destination).map_err(|e| e.to_string())?;
                Ok(())
            }
        })();
        if let Err(e) = result {
            let _ = std::fs::remove_file(&temp);
            return Err(format!(
                "Não foi possível criar o atalho em {}: {e}",
                destination.display()
            ));
        }
        Ok(destination)
    })
    .join()
    .map_err(|_| "Falha no criador de atalhos do Windows.".to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shortcut_roundtrip_is_idempotent_with_unicode_and_spaces() {
        let root = std::env::current_dir()
            .unwrap()
            .join("test-results")
            .join(format!("atalho com espaços-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let exe = std::env::current_exe().unwrap();
        let data = root.join("Dados café");
        std::fs::create_dir_all(&data).unwrap();
        let dest = root.join("Taskboard.lnk");
        create(exe.clone(), data.clone(), Some(dest.clone())).unwrap();
        create(exe.clone(), data.clone(), Some(dest.clone())).unwrap();
        let link = inspect(dest.clone()).unwrap();
        assert_eq!(
            std::fs::canonicalize(link.target).unwrap(),
            std::fs::canonicalize(&exe).unwrap()
        );
        assert_eq!(PathBuf::from(link.working_directory), exe.parent().unwrap());
        assert_eq!(link.arguments, format!("--data-dir \"{}\"", data.display()));
        assert!(link.description.starts_with("Taskboard"));
        assert_eq!(
            std::fs::read_dir(&root)
                .unwrap()
                .filter(|p| p
                    .as_ref()
                    .unwrap()
                    .path()
                    .extension()
                    .is_some_and(|e| e == "lnk"))
                .count(),
            1
        );
        std::fs::remove_dir_all(root).unwrap();
    }
}
