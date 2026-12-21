//! The desktop's own file dialog on Linux: KDE's on Plasma, GNOME's on GNOME, and so on.
//!
//! The dialog plugin draws GTK's dialog on Linux whatever the desktop is. These commands ask the
//! XDG desktop portal (`org.freedesktop.portal.FileChooser`) instead, which hands the dialog to
//! the desktop's own portal backend. When no portal answers, the page falls back to the plugin's
//! GTK dialog, as before (`open` and `save` in confirm.ts). Other systems never call these.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// A file type to pick, as the dialog plugin takes it: `{ name, extensions }`.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub struct Filter {
    name: String,
    extensions: Vec<String>,
}

/// The dialog plugin's options for `open` and `save` that the portal can follow; the others are
/// ignored, as the plugin ignores them on Linux.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub struct Options {
    title: Option<String>,
    filters: Vec<Filter>,
    multiple: bool,
    directory: bool,
    default_path: Option<PathBuf>,
}

/// What the portal answered.
#[derive(Debug, PartialEq, Serialize)]
#[serde(tag = "outcome", rename_all = "camelCase")]
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub enum Picked {
    /// The paths picked: one, unless `multiple` was asked for.
    Chosen { paths: Vec<String> },
    /// The dialog was closed without picking anything.
    Cancelled,
    /// No portal dialog: the page opens the plugin's GTK dialog instead.
    Unavailable,
}

/// The portal's dialog for opening files or folders.
#[tauri::command]
pub async fn portal_open(options: Options) -> Picked {
    #[cfg(target_os = "linux")]
    return linux::open(options).await;
    #[cfg(not(target_os = "linux"))]
    {
        let _ = options;
        Picked::Unavailable
    }
}

/// The portal's dialog for saving a file.
#[tauri::command]
pub async fn portal_save(options: Options) -> Picked {
    #[cfg(target_os = "linux")]
    return linux::save(options).await;
    #[cfg(not(target_os = "linux"))]
    {
        let _ = options;
        Picked::Unavailable
    }
}

/// The folder to start in and the file name to suggest, read from `defaultPath` the way the
/// dialog plugin reads it (its `set_default_path` for desktops).
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn start(default_path: Option<PathBuf>) -> (Option<PathBuf>, Option<String>) {
    let Some(path) = default_path else {
        return (None, None);
    };
    let path: PathBuf = path.components().collect();
    if path.is_file() || !path.exists() {
        match (path.parent(), path.file_name()) {
            (Some(parent), Some(name)) => ((parent.components().count() > 0).then(|| parent.to_path_buf()), Some(name.to_string_lossy().into_owned())),
            _ => (Some(path), None),
        }
    } else {
        (Some(path), None)
    }
}

/// A `file://` URI from the portal as a local path; `None` for anything else.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn local_path(uri: &str) -> Option<String> {
    let url = tauri::Url::parse(uri).ok()?;
    if url.scheme() != "file" {
        return None;
    }
    Some(url.to_file_path().ok()?.to_string_lossy().into_owned())
}

#[cfg(target_os = "linux")]
mod linux {
    use ashpd::desktop::file_chooser::{FileFilter, SelectedFiles};
    use ashpd::desktop::{Request, ResponseError};

    use std::path::PathBuf;

    use super::{Filter, Options, Picked, local_path, start};

    /// As rfd builds its portal filters: "*" or nothing is every file, anything else `*.ext`.
    pub(super) fn filter(f: &Filter) -> FileFilter {
        f.extensions.iter().fold(FileFilter::new(&f.name), |filter, ext| if ext.is_empty() || ext == "*" { filter.glob("*") } else { filter.glob(&format!("*.{ext}")) })
    }

    pub(super) async fn open(options: Options) -> Picked {
        let (folder, _) = start(options.default_path);
        let request = SelectedFiles::open_file()
            .title(options.title.as_deref())
            .multiple(options.multiple)
            .directory(options.directory)
            .filters(options.filters.iter().map(filter))
            .current_folder::<PathBuf>(folder);
        match request {
            Ok(request) => answer(request.send().await),
            Err(e) => unavailable(e),
        }
    }

    pub(super) async fn save(options: Options) -> Picked {
        let (folder, name) = start(options.default_path);
        let request = SelectedFiles::save_file().title(options.title.as_deref()).current_name(name.as_deref()).filters(options.filters.iter().map(filter)).current_folder::<PathBuf>(folder);
        match request {
            Ok(request) => answer(request.send().await),
            Err(e) => unavailable(e),
        }
    }

    fn answer(sent: ashpd::Result<Request<SelectedFiles>>) -> Picked {
        let files = match sent.and_then(|request| request.response()) {
            Ok(files) => files,
            Err(ashpd::Error::Response(ResponseError::Cancelled)) => return Picked::Cancelled,
            Err(e) => return unavailable(e),
        };
        let paths: Vec<String> = files.uris().iter().filter_map(|uri| local_path(uri.as_str())).collect();
        if paths.is_empty() {
            return unavailable("no local file in the answer");
        }
        Picked::Chosen { paths }
    }

    fn unavailable(why: impl std::fmt::Display) -> Picked {
        log::warn!("file dialog: no portal dialog ({why}), GTK's instead");
        Picked::Unavailable
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn a_bare_file_name_is_only_suggested() {
        assert_eq!(start(Some("Gaming.hubdeck".into())), (None, Some("Gaming.hubdeck".into())));
    }

    #[test]
    fn a_new_file_in_a_folder_starts_there() {
        assert_eq!(start(Some("/tmp/no-such-file.png".into())), (Some("/tmp".into()), Some("no-such-file.png".into())));
    }

    #[test]
    fn an_existing_folder_is_where_it_starts() {
        assert_eq!(start(Some("/tmp".into())), (Some("/tmp".into()), None));
        assert_eq!(start(None), (None, None));
    }

    #[test]
    fn portal_uris_become_paths() {
        assert_eq!(local_path("file:///home/me/My%20Icons/k%C3%A9y.png").as_deref(), Some("/home/me/My Icons/kéy.png"));
        assert_eq!(local_path("https://example.com/a.png"), None);
        assert_eq!(local_path("not a uri"), None);
    }

    #[test]
    fn filters_match_rfd() {
        let f = |extensions: &[&str]| {
            let filter = Filter { name: "Pictures".into(), extensions: extensions.iter().map(|e| e.to_string()).collect() };
            linux::filter(&filter).pattern_filters().into_iter().map(String::from).collect::<Vec<_>>()
        };
        assert_eq!(f(&["png", "jpg"]), ["*.png", "*.jpg"]);
        assert_eq!(f(&["*"]), ["*"]);
    }

    #[test]
    fn answers_reach_the_page_as_it_reads_them() {
        let json = |p: Picked| serde_json::to_string(&p).unwrap();
        assert_eq!(json(Picked::Chosen { paths: vec!["/a".into()] }), r#"{"outcome":"chosen","paths":["/a"]}"#);
        assert_eq!(json(Picked::Cancelled), r#"{"outcome":"cancelled"}"#);
        assert_eq!(json(Picked::Unavailable), r#"{"outcome":"unavailable"}"#);
    }
}
