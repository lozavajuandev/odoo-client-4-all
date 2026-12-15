use serde::Serialize;
use url::Url;

use crate::InstanceId;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct TabId(u32);

impl std::fmt::Display for TabId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Tab {
    pub id: TabId,
    pub instance: InstanceId,
    pub title: String,
    pub url: Url,
}

const REMEMBERED_CLOSED_TABS: usize = 20;

/// The order of the tabs and which one is in front.
#[derive(Debug, Default)]
pub struct Tabs {
    list: Vec<Tab>,
    active: Option<TabId>,
    closed: Vec<(InstanceId, Url)>,
    last_id: u32,
}

impl Tabs {
    pub fn list(&self) -> &[Tab] {
        &self.list
    }

    pub fn active(&self) -> Option<TabId> {
        self.active
    }

    pub fn get(&self, id: TabId) -> Option<&Tab> {
        self.list.iter().find(|tab| tab.id == id)
    }

    pub fn get_mut(&mut self, id: TabId) -> Option<&mut Tab> {
        self.list.iter_mut().find(|tab| tab.id == id)
    }

    /// Opens a tab next to the active one and brings it to the front.
    pub fn open(&mut self, instance: InstanceId, url: Url) -> TabId {
        self.last_id += 1;
        let id = TabId(self.last_id);
        let at = self
            .active
            .and_then(|active| self.position(active))
            .map_or(self.list.len(), |i| i + 1);
        let tab = Tab {
            id,
            instance,
            title: String::new(),
            url,
        };
        self.list.insert(at, tab);
        self.active = Some(id);
        id
    }

    /// Returns false when the tab does not exist.
    pub fn activate(&mut self, id: TabId) -> bool {
        let exists = self.position(id).is_some();
        if exists {
            self.active = Some(id);
        }
        exists
    }

    /// Closing the active tab activates the one that takes its place.
    pub fn close(&mut self, id: TabId) -> Option<Tab> {
        let at = self.position(id)?;
        let tab = self.list.remove(at);
        if self.active == Some(id) {
            self.active = self
                .list
                .get(at)
                .or_else(|| self.list.last())
                .map(|tab| tab.id);
        }
        self.closed.push((tab.instance, tab.url.clone()));
        if self.closed.len() > REMEMBERED_CLOSED_TABS {
            self.closed.remove(0);
        }
        Some(tab)
    }

    pub fn pop_closed(&mut self) -> Option<(InstanceId, Url)> {
        self.closed.pop()
    }

    /// The tab `offset` places away from the active one, wrapping around.
    pub fn neighbour(&self, offset: isize) -> Option<TabId> {
        let at = self.position(self.active?)? as isize;
        let len = self.list.len() as isize;
        Some(self.list[(at + offset).rem_euclid(len) as usize].id)
    }

    fn position(&self, id: TabId) -> Option<usize> {
        self.list.iter().position(|tab| tab.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tabs(n: usize) -> (Tabs, Vec<TabId>) {
        let mut tabs = Tabs::default();
        let instance = InstanceId::random();
        let ids = (0..n)
            .map(|i| {
                let url = Url::parse(&format!("https://erp.example.com/{i}")).unwrap();
                tabs.open(instance, url)
            })
            .collect();
        (tabs, ids)
    }

    fn order(tabs: &Tabs) -> Vec<TabId> {
        tabs.list().iter().map(|tab| tab.id).collect()
    }

    #[test]
    fn opens_next_to_the_active_tab() {
        let (mut tabs, ids) = tabs(3);
        tabs.activate(ids[0]);
        let new = tabs.open(InstanceId::random(), Url::parse("https://a.test/").unwrap());
        assert_eq!(order(&tabs), [ids[0], new, ids[1], ids[2]]);
        assert_eq!(tabs.active(), Some(new));
    }

    #[test]
    fn closing_the_active_tab_activates_its_neighbour() {
        let (mut tabs, ids) = tabs(3);
        tabs.activate(ids[1]);
        tabs.close(ids[1]);
        assert_eq!(tabs.active(), Some(ids[2]));
        tabs.close(ids[2]);
        assert_eq!(tabs.active(), Some(ids[0]));
        tabs.close(ids[0]);
        assert_eq!(tabs.active(), None);
        assert_eq!(tabs.neighbour(1), None);
    }

    #[test]
    fn closing_another_tab_keeps_the_active_one() {
        let (mut tabs, ids) = tabs(3);
        tabs.close(ids[0]);
        assert_eq!(tabs.active(), Some(ids[2]));
        assert!(tabs.close(ids[0]).is_none());
        assert!(!tabs.activate(ids[0]));
    }

    #[test]
    fn neighbours_wrap_around() {
        let (tabs, ids) = tabs(3);
        assert_eq!(tabs.neighbour(1), Some(ids[0]));
        assert_eq!(tabs.neighbour(-1), Some(ids[1]));
    }

    #[test]
    fn reopens_in_reverse_order_and_forgets_the_oldest() {
        let (mut tabs, ids) = tabs(REMEMBERED_CLOSED_TABS + 5);
        for id in ids {
            tabs.close(id);
        }
        let mut reopened = 0;
        let mut last = None;
        while let Some((_, url)) = tabs.pop_closed() {
            last.get_or_insert(url);
            reopened += 1;
        }
        assert_eq!(reopened, REMEMBERED_CLOSED_TABS);
        assert_eq!(last.unwrap().path(), "/24");
    }
}
