//! The files saved since the app started.

use std::path::{Path, PathBuf};

use client_core::TabId;
use serde::Serialize;
use url::Url;

const REMEMBERED: usize = 30;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Running,
    Done,
    Failed,
}

#[derive(Clone, Debug, Serialize)]
pub struct Download {
    pub id: u32,
    pub name: String,
    pub status: Status,
    #[serde(skip)]
    tab: TabId,
    #[serde(skip)]
    url: Url,
    #[serde(skip)]
    path: PathBuf,
}

/// The most recent first.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(transparent)]
pub struct Downloads {
    list: Vec<Download>,
    #[serde(skip)]
    last_id: u32,
}

fn name(path: &Path) -> String {
    let name = path.file_name().unwrap_or_default();
    name.to_string_lossy().into_owned()
}

impl Downloads {
    pub fn start(&mut self, tab: TabId, url: Url, path: &Path) {
        self.last_id += 1;
        self.list.insert(
            0,
            Download {
                id: self.last_id,
                name: name(path),
                status: Status::Running,
                tab,
                url,
                path: path.to_owned(),
            },
        );
        self.list.truncate(REMEMBERED);
    }

    /// Not every system says where the file ended up. The engine does not say
    /// which download it was either, so the oldest one of that address it is.
    pub fn finish(&mut self, tab: TabId, url: &Url, path: Option<PathBuf>, success: bool) {
        let mut running = self.list.iter_mut().rev();
        let found =
            running.find(|one| one.tab == tab && one.url == *url && one.status == Status::Running);
        let Some(download) = found else { return };
        if let Some(path) = path.filter(|path| path.is_absolute()) {
            download.name = name(&path);
            download.path = path;
        }
        download.status = if success {
            Status::Done
        } else {
            Status::Failed
        };
    }

    pub fn is_running(&self, tab: TabId) -> bool {
        let mut list = self.list.iter();
        list.any(|one| one.tab == tab && one.status == Status::Running)
    }

    /// Nobody reports the end of a download once its tab is gone.
    pub fn abandon(&mut self, tab: TabId) {
        self.list
            .retain(|one| one.tab != tab || one.status != Status::Running);
    }

    pub fn file(&self, id: u32) -> Option<PathBuf> {
        let mut list = self.list.iter();
        list.find(|one| one.id == id && one.status == Status::Done)
            .map(|one| one.path.clone())
    }
}
