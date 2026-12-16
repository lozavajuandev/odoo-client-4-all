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
    (is_web_link(&page) && !has_credentials(&page)).then_some(page)
}

/// A web address as it is. The system sends us all of them, from every program,
/// when the app is the default browser.
pub fn is_web_link(link: &Url) -> bool {
    matches!(link.scheme(), "http" | "https")
}

/// `https://user:password@host` would sign in as whoever made the link.
pub fn has_credentials(page: &Url) -> bool {
    !page.username().is_empty() || page.password().is_some()
}

const SAFARI: &str = "com.apple.Safari";

/// Which program opens the rest of the web when we are the default browser: the
/// one that was before us, if it is still `installed`, or Safari. It is never
/// us, because the link would come back for ever.
pub fn other_browser<'a>(
    us: &str,
    before: Option<&'a str>,
    installed: impl Fn(&str) -> bool,
) -> &'a str {
    before
        .filter(|before| !before.eq_ignore_ascii_case(us) && installed(before))
        .unwrap_or(SAFARI)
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
    fn tells_web_links_apart() {
        for (link, web, credentials) in [
            ("https://erp.test/odoo", true, false),
            ("http://erp.test/", true, false),
            ("https://me@erp.test/", true, true),
            ("https://me:secret@erp.test/", true, true),
            ("ohdoo://open?url=https://erp.test/", false, false),
            ("file:///etc/passwd", false, false),
        ] {
            let link = Url::parse(link).unwrap();
            assert_eq!(is_web_link(&link), web, "{link}");
            assert_eq!(has_credentials(&link), credentials, "{link}");
        }
    }

    #[test]
    fn the_rest_of_the_web_never_comes_back_to_us() {
        let all = |_: &str| true;
        assert_eq!(other_browser("us", Some("dia"), all), "dia");
        assert_eq!(other_browser("us", Some("dia"), |_| false), SAFARI);
        assert_eq!(other_browser("us", Some("US"), all), SAFARI);
        assert_eq!(other_browser("us", None, all), SAFARI);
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
