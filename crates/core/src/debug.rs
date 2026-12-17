//! The developer mode of Odoo. A page turns it on or off with `debug` in its
//! address; the server then remembers it for the whole session of the person.

use serde::{Deserialize, Serialize};
use url::Url;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeveloperMode {
    Off,
    On,
    /// Also loads the scripts and styles one by one, without packing them.
    Assets,
}

impl DeveloperMode {
    /// Reads `odoo.debug` of a page: "", "1", "assets" or "assets,tests".
    pub fn of_page(debug: &str) -> Self {
        match debug {
            "" => Self::Off,
            _ if debug.split(',').any(|mode| mode == "assets") => Self::Assets,
            _ => Self::On,
        }
    }

    #[must_use]
    pub fn toggled(self) -> Self {
        match self {
            Self::Off => Self::On,
            Self::On | Self::Assets => Self::Off,
        }
    }

    /// The same page in this mode.
    #[must_use]
    pub fn address(self, page: &Url) -> Url {
        let value = match self {
            Self::Off => "0",
            Self::On => "1",
            Self::Assets => "assets",
        };
        with_debug(page, Some(value))
    }
}

/// The same page in whatever mode the session is. A tab that loads much later
/// must not bring back a mode that was turned off in the meantime.
#[must_use]
pub fn without_mode(page: &Url) -> Url {
    with_debug(page, None)
}

/// Leaves the rest of the query as it was written.
fn with_debug(page: &Url, value: Option<&str>) -> Url {
    let others = page.query().unwrap_or_default().split('&');
    let others = others.filter(|one| !one.is_empty() && one.split('=').next() != Some("debug"));
    let debug = value.map(|value| format!("debug={value}"));
    let query: Vec<&str> = others.chain(debug.as_deref()).collect();
    let mut page = page.clone();
    page.set_query((!query.is_empty()).then(|| query.join("&")).as_deref());
    page
}

#[cfg(test)]
mod tests {
    use super::*;
    use DeveloperMode::{Assets, Off, On};

    #[test]
    fn reads_the_mode_of_a_page() {
        for (debug, mode) in [
            ("", Off),
            ("1", On),
            ("tests", On),
            ("assets", Assets),
            ("assets,tests", Assets),
            ("1,assets", Assets),
        ] {
            assert_eq!(DeveloperMode::of_page(debug), mode, "{debug}");
        }
    }

    #[test]
    fn toggling_twice_ends_where_it_began() {
        assert_eq!(Off.toggled(), On);
        assert_eq!(On.toggled(), Off);
        assert_eq!(Assets.toggled(), Off);
    }

    #[test]
    fn changes_only_the_mode_in_the_address() {
        for (page, mode, expected) in [
            ("/odoo/sales/7", On, "/odoo/sales/7?debug=1"),
            ("/odoo/sales?debug=1", Off, "/odoo/sales?debug=0"),
            (
                "/odoo?debug=0&a=b%20c",
                Assets,
                "/odoo?a=b%20c&debug=assets",
            ),
            ("/odoo?debug&x", On, "/odoo?x&debug=1"),
            ("/odoo?debugger=2", On, "/odoo?debugger=2&debug=1"),
            ("/web?debug=assets#action=5", On, "/web?debug=1#action=5"),
        ] {
            let address = |path: &str| Url::parse(&format!("https://erp.test{path}")).unwrap();
            assert_eq!(mode.address(&address(page)), address(expected));
        }
    }

    #[test]
    fn forgets_the_mode_of_an_address() {
        for (page, expected) in [
            ("https://erp.test/odoo?debug=1", "https://erp.test/odoo"),
            (
                "https://erp.test/odoo?a=1&debug=1#x",
                "https://erp.test/odoo?a=1#x",
            ),
            ("https://erp.test/odoo#x", "https://erp.test/odoo#x"),
        ] {
            assert_eq!(without_mode(&page.parse().unwrap()).as_str(), expected);
        }
    }
}
