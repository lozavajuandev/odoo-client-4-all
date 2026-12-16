use url::Url;

pub const SCHEME: &str = "ohdoo";

/// The page named by `ohdoo://open?url=https://…`. Any program or web page can
/// send such a link, so the caller must still check who owns the address.
pub fn linked_page(link: &Url) -> Option<Url> {
    if link.scheme() != SCHEME || link.host_str() != Some("open") {
        return None;
    }
    let (_, page) = link.query_pairs().find(|(name, _)| name == "url")?;
    let page = Url::parse(&page).ok()?;
    let plain = page.username().is_empty() && page.password().is_none();
    (matches!(page.scheme(), "http" | "https") && plain).then_some(page)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(link: &str) -> Option<String> {
        linked_page(&Url::parse(link).unwrap()).map(String::from)
    }

    #[test]
    fn reads_the_page_of_a_link() {
        assert_eq!(
            page("ohdoo://open?url=https%3A%2F%2Ferp.test%2Fodoo%2Fsales%2F7%3Fdebug%3D1%23x"),
            Some("https://erp.test/odoo/sales/7?debug=1#x".into())
        );
    }

    #[test]
    fn refuses_anything_else() {
        for link in [
            "ohdoo://open",
            "ohdoo://remove?url=https://erp.test/",
            "ohdoo://open?url=javascript:alert(1)",
            "ohdoo://open?url=file:///etc/passwd",
            "ohdoo://open?url=ohdoo://open",
            "ohdoo://open?url=https://me:secret@erp.test/",
            "https://open/?url=https://erp.test/",
        ] {
            assert_eq!(page(link), None, "{link}");
        }
    }
}
